mod transposition_table;
mod move_picker;
mod search_limits;

pub use transposition_table::TranspositionTable;

use std::{cmp::max, mem::MaybeUninit, sync::{Arc, atomic::{AtomicBool, AtomicU64, Ordering}}, time::{Duration, Instant}};

use crate::{board::{Board, history::IrreversibleState, mailbox_piece}, constants::*, context::Ctx, engine::SearchResult, movegen::{moves::{Move, MoveList}, *}, search::{move_picker::{loses_material, see_below, MovePicker, SearchHeuristics}, search_limits::SearchLimits, transposition_table::{Bound, TTProbe}}, uci::{GoParams, InfoLine, UciResponse}};
#[cfg(not(feature = "nnue"))]
use crate::evaluation::{Evaluation, PawnTable};
#[cfg(feature = "nnue")]
use crate::nnue::{AccumulatorStack, NETWORK};

/// Default size of the transposition table (UCI option Hash).
pub const DEFAULT_HASH_MB: usize = 32;

/// Time, node and stop limits are checked every this many nodes (power of two).
const CHECK_INTERVAL: u64 = 2048;

/// Safety margin of delta pruning in the quiescence search.
const DELTA_MARGIN: i32 = 200;

/// Reverse futility pruning up to this depth, with this margin per ply.
const RFP_DEPTH: i32 = 6;
const RFP_MARGIN: i32 = 80;

/// Late move pruning up to this depth: quiet moves after 3 + depth^2 moves are skipped.
const LMP_DEPTH: i32 = 4;

/// Null move pruning is used from this depth on.
const NULL_MOVE_DEPTH: i32 = 3;

/// Late move reductions: from this depth on, quiet moves after the first LMR_MIN_MOVES
/// moves are searched with reduced depth.
const LMR_MIN_DEPTH: i32 = 3;
const LMR_MIN_MOVES: usize = 3;
/// History score per ply of less reduction.
const LMR_HISTORY_DIVISOR: i32 = 8192;

/// Aspiration windows are used from this depth on (the scores of shallow searches are unstable).
const ASPIRATION_DEPTH: i32 = 4;
/// Initial half width of the aspiration window around the previous score.
const ASPIRATION_WINDOW: i32 = 50;

/// SEE pruning up to this depth: moves losing more than margin * depth are skipped.
const SEE_PRUNE_DEPTH: i32 = 6;
const SEE_QUIET_MARGIN: i32 = 60;
const SEE_CAPTURE_MARGIN: i32 = 100;

/// Singular extensions from this depth on, if the TT entry is at most 3 plies shallower.
const SINGULAR_DEPTH: i32 = 6;

/// Internal iterative reduction from this depth on.
const IIR_DEPTH: i32 = 4;

/// Static evaluation of a node in check (there is none).
const NO_EVAL: i32 = i32::MIN;

pub struct Search {
    pub ctx: Ctx,
    /// Shared by all threads of a Lazy SMP search.
    transposition_table: Arc<TranspositionTable>,
    /// Helper thread of Lazy SMP: searches silently and leaves new_search/clear of the
    /// shared TT to the main thread.
    helper: bool,
    /// Nodes of the helper threads, published every CHECK_INTERVAL nodes (for info lines).
    helper_nodes: Arc<AtomicU64>,
    #[cfg(not(feature = "nnue"))]
    pawn_table: PawnTable,
    /// Hidden layers of the NNUE along the search path.
    #[cfg(feature = "nnue")]
    nnue: AccumulatorStack,
    search_limits: SearchLimits,
    /// Set from outside (UCI "stop"/"quit") to end the search as soon as possible.
    pub stop: Arc<AtomicBool>,
    /// Set as soon as a limit is hit; the running iteration is then discarded.
    aborted: bool,
    nodes: u64,
    start_time: Instant,
    /// Print UCI "info" lines after every finished iteration.
    pub print_info: bool,
    /// Killers and history tables for move ordering.
    heuristics: SearchHeuristics,
    /// Move played at each ply of the current line (for countermove/continuation history).
    move_stack: [Move; MAX_PLY as usize],
    /// Static evaluation at each ply of the current line (NO_EVAL in check).
    eval_stack: [i32; MAX_PLY as usize],
    /// Move left out at each ply (singular extension verification search).
    excluded: [Move; MAX_PLY as usize],
    /// Depth of the running iteration.
    root_depth: i32,
    /// `board.history.len()` at the root, to tell game history from the search path.
    root_history_len: usize,
    /// Late move reduction by [depth][move number].
    reductions: [[i32; 64]; 64],
}

impl Search {

    pub fn init() -> Self {
        Self {
            ctx: Ctx::init(),
            transposition_table: Arc::new(TranspositionTable::with_mb(DEFAULT_HASH_MB)),
            helper: false,
            helper_nodes: Arc::new(AtomicU64::new(0)),
            #[cfg(not(feature = "nnue"))]
            pawn_table: PawnTable::new(),
            #[cfg(feature = "nnue")]
            nnue: AccumulatorStack::new(),
            search_limits: SearchLimits::empty(),
            stop: Arc::new(AtomicBool::new(false)),
            aborted: false,
            nodes: 0,
            start_time: Instant::now(),
            print_info: true,
            heuristics: SearchHeuristics::new(),
            move_stack: [Move::NULL; MAX_PLY as usize],
            eval_stack: [NO_EVAL; MAX_PLY as usize],
            excluded: [Move::NULL; MAX_PLY as usize],
            root_depth: 0,
            root_history_len: 0,
            reductions: reduction_table(),
        }
    }

    /// A Lazy SMP helper thread of `main`: it shares the TT and the helper node counter,
    /// and stops when `stop` is set.
    pub fn helper(main: &Search, stop: Arc<AtomicBool>) -> Self {
        let mut search = Self::init();
        search.transposition_table = Arc::clone(&main.transposition_table);
        search.helper_nodes = Arc::clone(&main.helper_nodes);
        search.stop = stop;
        search.helper = true;
        search.print_info = false;
        search
    }

    pub fn transposition_table(&self) -> Arc<TranspositionTable> {
        Arc::clone(&self.transposition_table)
    }

    pub fn set_transposition_table(&mut self, table: Arc<TranspositionTable>) {
        self.transposition_table = table;
    }

    /// Nodes searched by the last `find_best_move` of this thread.
    pub fn nodes(&self) -> u64 {
        self.nodes
    }

    /// Call on the main thread before a search with helpers.
    pub fn reset_helper_nodes(&self) {
        self.helper_nodes.store(0, Ordering::Relaxed);
    }

    /// Forgets everything learned in earlier searches (ucinewgame, bench).
    /// The shared TT is cleared by the main thread only.
    pub fn clear(&mut self) {
        if !self.helper {
            self.transposition_table.clear();
        }
        self.heuristics = SearchHeuristics::new();
    }

    pub fn find_best_move(&mut self, board: &mut Board, params: &GoParams) -> SearchResult {
        self.start_time = Instant::now();
        self.nodes = 0;
        self.aborted = false;
        self.search_limits = SearchLimits::init(params, board.side_to_move);
        if !self.helper {
            self.transposition_table.new_search();
        }
        self.heuristics.clear_killers();
        self.root_history_len = board.history.len();
        #[cfg(feature = "nnue")]
        self.nnue.reset(&NETWORK, board);

        // Without a depth limit the search runs until a time/node limit or "stop".
        let max_depth = self.search_limits.depth.map_or(MAX_PLY - 1, |d| (d as i32).clamp(1, MAX_PLY - 1));

        // Iterative deepening: each iteration leaves its best moves in the TT,
        // which the next, deeper iteration searches first.
        let mut result: Option<SearchResult> = None;
        // Iterations in a row that ended with the same best move.
        let mut stable_iterations = 0;

        for depth in 1..=max_depth {
            let previous_score = result.as_ref().map(|r| r.score);
            self.root_depth = depth;
            let iteration = self.aspiration_search(board, depth, previous_score);

            if self.aborted {
                // An unfinished iteration is only used if there is nothing better.
                if result.is_none() {
                    result = Some(iteration);
                }
                break;
            }

            self.report(board, depth, &iteration);
            let same_move = result.as_ref().is_some_and(|r| r.best_move == iteration.best_move);
            stable_iterations = if same_move { stable_iterations + 1 } else { 0 };
            let score_drop = previous_score.map_or(0, |previous| previous - iteration.score);
            result = Some(iteration);

            if self.should_stop() {
                break;
            }

            // A new iteration would most likely not finish in time. More time while the
            // best move keeps changing or the score drops, less once it is settled.
            if let Some(soft_time) = self.search_limits.soft_time {
                let stability = [1.5, 1.25, 1.0, 0.9, 0.8][stable_iterations.min(4)];
                let drop = 1.0 + score_drop.clamp(0, 100) as f64 / 200.0;
                let limit = soft_time as f64 * stability * drop;
                if self.start_time.elapsed().as_millis() as f64 >= limit {
                    break;
                }
            }
        }

        // UCI: after "go infinite" the best move may only be sent after "stop".
        if self.search_limits.infinite {
            while !self.stop.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(1));
            }
        }

        let mut result = result.expect("at least one iteration is always started");
        result.nodes = self.nodes;
        result
    }

    /// Searches the root in a narrow window around the previous score, which gives more
    /// cutoffs than a full window. If the score falls outside, the window is widened.
    fn aspiration_search(&mut self, board: &mut Board, depth: i32, previous_score: Option<i32>) -> SearchResult {
        let mut delta = ASPIRATION_WINDOW;
        let (mut alpha, mut beta) = match previous_score {
            Some(score) if depth >= ASPIRATION_DEPTH && score.abs() < MATE - MAX_PLY => {
                ((score - delta).max(-INF), (score + delta).min(INF))
            }
            _ => (-INF, INF),
        };

        loop {
            let result = self.search_root(board, depth, alpha, beta);
            if self.aborted {
                return result;
            }

            if result.score <= alpha && alpha > -INF {
                // Fail low: the score is at most result.score.
                beta = (alpha + beta) / 2;
                alpha = (result.score - delta).max(-INF);
            } else if result.score >= beta && beta < INF {
                // Fail high: the score is at least result.score.
                beta = (result.score + delta).min(INF);
            } else {
                return result;
            }
            delta += delta / 2;
        }
    }

    fn search_root(&mut self, board: &mut Board, depth: i32, mut alpha: i32, beta: i32) -> SearchResult {
        self.nodes += 1;
        let alpha_original = alpha;
        let mut moves = MoveList::default();
        generate_legal_moves(&self.ctx, board, &mut moves);

        if moves.len == 0 {
            let score = if in_check(&self.ctx, board) { -MATE } else { 0 };
            return SearchResult { best_move: "0000".into(), score, nodes: 0 };
        }

        self.eval_stack[0] = if in_check(&self.ctx, board) {
            NO_EVAL
        } else {
            self.evaluate(board)
        };

        // Best move of the previous iteration first.
        let tt_move = self.transposition_table.probe(board.hash, 0, 0, alpha, beta).best_move;
        let mut picker = MovePicker::new(board, &mut moves, tt_move, [Move::NULL; 2], Move::NULL, Move::NULL);

        // Fallback in case the iteration is aborted before the first move is finished.
        let mut best_move = Move::NULL;
        let mut best_score = -INF;

        while let Some(mv) = picker.next(&self.ctx, board, &self.heuristics) {
            let first = best_move.is_null();
            if first {
                best_move = mv;
            }
            self.move_stack[0] = mv;
            let state = self.make_move(board, mv);
            self.transposition_table.prefetch(board.hash);
            let score = self.search_child(board, depth - 1, 1, alpha, beta, first, 0);
            self.unmake_move(board, mv, state);

            if self.aborted {
                break;
            }

            if score > best_score {
                best_score = score;
                if score > alpha {
                    alpha = score;
                    best_move = mv;
                }
            }
            if alpha >= beta {
                break;
            }
        }

        if !self.aborted {
            let bound = if best_score >= beta {
                Bound::Lower
            } else if best_score > alpha_original {
                Bound::Exact
            } else {
                Bound::Upper
            };
            let eval = self.eval_stack[0];
            self.transposition_table.store(board.hash, depth, best_score, bound, best_move, 0, (eval != NO_EVAL).then_some(eval));
        }
        SearchResult { best_move: best_move.to_uci(), score: best_score, nodes: 0 }
    }

    /// Principal variation search: the first move is searched with the full window. The
    /// other moves only have to be proven worse than it (null window, cheap), and are
    /// searched again with the full window if one turns out better. A move searched with
    /// `reduction` (LMR) that beats alpha is first searched again with the full depth.
    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    fn search_child(&mut self, board: &mut Board, depth: i32, ply: i32, alpha: i32, beta: i32, first: bool, reduction: i32) -> i32 {
        if first {
            return -self.search(board, depth, ply, -beta, -alpha);
        }
        let mut score = -self.search(board, depth - reduction, ply, -alpha - 1, -alpha);
        if reduction > 0 && score > alpha && !self.aborted {
            score = -self.search(board, depth, ply, -alpha - 1, -alpha);
        }
        if score > alpha && score < beta && !self.aborted {
            score = -self.search(board, depth, ply, -beta, -alpha);
        }
        score
    }

    fn search(&mut self, board: &mut Board, mut depth: i32, ply: i32, mut alpha: i32, beta: i32) -> i32 {
        if depth <= 0 {
            return self.quiescence(board, ply, alpha, beta);
        }

        if self.check_limits() {
            return 0;
        }

        if board.is_search_repetition(self.root_history_len) {
            return 0;
        }
        if board.halfmove_clock >= 100 {
            return if is_checkmate(&self.ctx, board) { -MATE + ply } else { 0 };
        }
        if ply >= MAX_PLY - 1 {
            return self.evaluate(board);
        }

        let alpha_original = alpha;
        let pv_node = beta - alpha > 1;
        let excluded = self.excluded[ply as usize];
        let probe = self.transposition_table.probe(board.hash, depth, ply, alpha, beta);
        // Not in PV nodes: there the exact line matters, and a TT score from another
        // path (or another window) would cut it short. Not without the excluded move either.
        if !pv_node && excluded.is_null() {
            if let Some(score) = probe.cutoff {
                return score;
            }
        }

        let ply_index = ply as usize;
        let previous_move = self.move_stack[ply_index - 1];
        let in_check = in_check(&self.ctx, board);
        let static_eval = if in_check { -INF } else { self.static_eval(board, &probe) };
        self.eval_stack[ply_index] = if in_check { NO_EVAL } else { static_eval };
        // The position got better for the side to move since its last move (two plies ago):
        // then prune less. Without a comparison (in check) assume it did.
        let improving = !in_check
            && (ply_index < 2 || self.eval_stack[ply_index - 2] == NO_EVAL || static_eval > self.eval_stack[ply_index - 2]);

        // A TT bound that proves the static evaluation wrong is the better estimate for pruning.
        let mut eval = static_eval;
        if let Some(hit) = probe.hit {
            if !in_check
                && hit.score.abs() < MATE - MAX_PLY
                && match hit.bound {
                    Bound::Exact => true,
                    Bound::Lower => hit.score > eval,
                    Bound::Upper => hit.score < eval,
                }
            {
                eval = hit.score;
            }
        }

        // Reverse futility pruning: close to the leaves, a position far above beta will
        // stay above it. Not in PV nodes, in check or when mate scores are at stake.
        if !pv_node
            && !in_check
            && depth <= RFP_DEPTH
            && beta.abs() < MATE - MAX_PLY
            && eval - RFP_MARGIN * (depth - improving as i32) >= beta
        {
            return eval;
        }

        // Null move pruning: if passing the turn still holds beta in a reduced search,
        // a real move will most likely do so too. Not in PV nodes, in check or after a null
        // move, and not without pieces (zugzwang: in pawn endings passing would often help).
        if !pv_node
            && !in_check
            && depth >= NULL_MOVE_DEPTH
            && !previous_move.is_null()
            && excluded.is_null()
            && beta.abs() < MATE - MAX_PLY
            && has_pieces(board)
            && eval >= beta
        {
            let reduction = 3 + depth / 4;
            self.move_stack[ply_index] = Move::NULL;
            let state = board.make_null_move();
            let score = -self.search(board, depth - 1 - reduction, ply + 1, -beta, -beta + 1);
            board.unmake_null_move(state);

            if self.aborted {
                return 0;
            }
            if score >= beta {
                // A mate found after passing is not proven for the real moves.
                return if score >= MATE - MAX_PLY { beta } else { score };
            }
        }

        // Internal iterative reduction: without a TT move the move ordering is poor, so
        // search one ply less; this is cheaper and leaves a best move for the next visit.
        if depth >= IIR_DEPTH && probe.best_move.is_null() {
            depth -= 1;
        }

        let mut moves = MoveList::default();
        generate_legal_moves(&self.ctx, board, &mut moves);

        if moves.len == 0 {
            return if in_check { -MATE + ply } else { 0 };
        }

        let killers = self.heuristics.killers[ply_index];
        let countermove = self.heuristics.countermove(board, previous_move);
        let previous = SearchHeuristics::previous(board, previous_move);
        let mut picker = MovePicker::new(board, &mut moves, probe.best_move, killers, countermove, previous_move);

        let mut best_move = Move::NULL;
        let mut best_score: i32 = -INF;

        // Moves searched without a cutoff; they get a history malus on a later cutoff.
        // Quiet moves are collected from the front, captures from the back.
        // Only tried[..quiet_count] and tried[capture_start..] are written (no need to clear it per node).
        let mut tried = [const { MaybeUninit::<Move>::uninit() }; MAX_MOVES];
        let mut quiet_count = 0;
        let mut capture_start = MAX_MOVES;
        let mut searched = 0;

        while let Some(mv) = picker.next(&self.ctx, board, &self.heuristics) {
            if mv == excluded {
                continue;
            }
            let quiet = !mv.is_capture() && !mv.is_promotion();

            // Pruning of quiet moves close to the leaves, once a move was searched that is
            // not getting mated. Not in PV nodes or in check.
            if quiet && !pv_node && !in_check && searched > 0 && best_score > -MATE + MAX_PLY {
                // Late move pruning: with good ordering, late quiet moves are rarely better.
                if depth <= LMP_DEPTH && searched >= ((3 + depth * depth) / (2 - improving as i32)) as usize {
                    picker.skip_quiets();
                    continue;
                }
            }

            // SEE pruning: near the leaves, skip moves that lose too much material.
            if !pv_node && !in_check && searched > 0 && best_score > -MATE + MAX_PLY && depth <= SEE_PRUNE_DEPTH {
                let margin = if quiet { SEE_QUIET_MARGIN } else { SEE_CAPTURE_MARGIN };
                if see_below(&self.ctx, board, mv, -margin * depth) {
                    continue;
                }
            }

            let history = if quiet { self.heuristics.quiet_score(board, mv, previous) } else { 0 };

            // Singular extension: if every other move fails clearly below the TT score
            // (searched with reduced depth), the TT move is the only good one: search it
            // one ply deeper. If even the others reach beta, several moves do: cut off.
            let mut extension = 0;
            if mv == probe.best_move && excluded.is_null() && depth >= SINGULAR_DEPTH && ply < 2 * self.root_depth {
                if let Some(hit) = probe.hit {
                    if hit.depth >= depth - 3 && hit.bound != Bound::Upper && hit.score.abs() < MATE - MAX_PLY {
                        let singular_beta = hit.score - 2 * depth;
                        self.excluded[ply_index] = mv;
                        let score = self.search(board, (depth - 1) / 2, ply, singular_beta - 1, singular_beta);
                        self.excluded[ply_index] = Move::NULL;
                        if self.aborted {
                            return 0;
                        }
                        if score < singular_beta {
                            extension = 1;
                        } else if singular_beta >= beta {
                            return singular_beta;
                        }
                    }
                }
            }

            self.move_stack[ply_index] = mv;
            let state = self.make_move(board, mv);
            self.transposition_table.prefetch(board.hash);
            let new_depth = depth - 1 + extension;

            // Late move reductions: with good move ordering, late quiet moves are rarely best.
            // Not for checking moves (tested last, as it is the most expensive condition).
            let mut reduction = 0;
            if depth >= LMR_MIN_DEPTH
                && searched >= LMR_MIN_MOVES
                && !in_check
                && !mv.is_capture()
                && !mv.is_promotion()
                && !self::in_check(&self.ctx, board)
            {
                reduction = self.reductions[(depth as usize).min(63)][searched.min(63)] - pv_node as i32 + !improving as i32;
                // Moves that often caused cutoffs elsewhere are reduced less, bad ones more.
                reduction -= history / LMR_HISTORY_DIVISOR;
                if mv == killers[0] || mv == killers[1] || mv == countermove {
                    reduction -= 1;
                }
                // The reduced search keeps at least one ply.
                reduction = reduction.clamp(0, depth - 2);
            }

            let score = self.search_child(board, new_depth, ply + 1, alpha, beta, searched == 0, reduction);
            self.unmake_move(board, mv, state);
            searched += 1;

            if self.aborted {
                return 0;
            }

            if score > best_score {
                best_score = score;
                best_move = mv;
            }

            alpha = max(score, alpha);

            if alpha >= beta {
                if mv.is_capture() {
                    self.heuristics.update_capture(board, depth, mv, initialized(&tried[capture_start..]));
                } else if !mv.is_promotion() {
                    self.heuristics.update_quiet(board, ply_index, depth, mv, initialized(&tried[..quiet_count]), previous_move);
                }
                break;
            }

            if mv.is_capture() {
                capture_start -= 1;
                tried[capture_start] = MaybeUninit::new(mv);
            } else if !mv.is_promotion() {
                tried[quiet_count] = MaybeUninit::new(mv);
                quiet_count += 1;
            }
        }

        let flag = if best_score <= alpha_original {
            Bound::Upper
        } else if best_score >= beta {
            Bound::Lower
        } else {
            Bound::Exact
        };

        // A search without the excluded move must not overwrite the real result.
        if excluded.is_null() {
            self.transposition_table.store(board.hash, depth, best_score, flag, best_move, ply, (!in_check).then_some(static_eval));
        }

        best_score
    }

    /// Static evaluation from the view of the side to move: the NNUE or the handcrafted one.
    #[inline(always)]
    fn evaluate(&mut self, board: &Board) -> i32 {
        #[cfg(feature = "nnue")]
        return self.nnue.evaluate(&NETWORK, board.side_to_move);
        #[cfg(not(feature = "nnue"))]
        return Evaluation::evaluate(&self.ctx, board, &mut self.pawn_table);
    }

    /// Makes a move of the search (the NNUE follows it).
    #[inline(always)]
    fn make_move(&mut self, board: &mut Board, mv: Move) -> IrreversibleState {
        #[cfg(feature = "nnue")]
        self.nnue.push(board, mv);
        board.make_move(mv)
    }

    #[inline(always)]
    fn unmake_move(&mut self, board: &mut Board, mv: Move, state: IrreversibleState) {
        board.unmake_move(mv, state);
        #[cfg(feature = "nnue")]
        self.nnue.pop();
    }

    /// The static evaluation, taken from the TT entry if it has one.
    #[inline(always)]
    fn static_eval(&mut self, board: &Board, probe: &TTProbe) -> i32 {
        match probe.hit.and_then(|hit| hit.eval) {
            Some(eval) => eval,
            None => self.evaluate(board),
        }
    }

    fn quiescence(&mut self, board: &mut Board, ply: i32, mut alpha: i32, beta: i32) -> i32 {
        if self.check_limits() {
            return 0;
        }

        // Only quiet evasions advance the clock here, so this is rare.
        if board.halfmove_clock >= 100 {
            return if is_checkmate(&self.ctx, board) { -MATE + ply } else { 0 };
        }

        let alpha_original = alpha;
        let probe = self.transposition_table.probe(board.hash, 0, ply, alpha, beta);
        if let Some(score) = probe.cutoff {
            return score;
        }

        if ply >= MAX_PLY - 1 {
            return self.evaluate(board);
        }

        let in_check = in_check(&self.ctx, board);
        let mut stand_pat = -INF;

        if !in_check {
            stand_pat = self.static_eval(board, &probe);

            if stand_pat >= beta {
                self.transposition_table.store(board.hash, 0, stand_pat, Bound::Lower, Move::NULL, ply, Some(stand_pat));
                return stand_pat;
            }

            if stand_pat > alpha {
                alpha = stand_pat;
            }
        }

        // In check every evasion is searched, otherwise only captures.
        let mut moves = MoveList::default();
        if in_check {
            generate_legal_moves(&self.ctx, board, &mut moves);
        } else {
            generate_captures(&self.ctx, board, &mut moves);
        }

        // The static evaluation for the TT (none in check).
        let eval = (!in_check).then_some(stand_pat);

        if moves.len == 0 {
            if in_check {
                return -MATE + ply;
            }

            self.store_qsearch(board.hash, alpha, alpha_original, beta, Move::NULL, ply, eval);
            return alpha;
        }

        // Only the slots 0..moves.len are written (no need to clear all of them per node).
        let mut scores = [const { MaybeUninit::<i32>::uninit() }; MAX_MOVES];
        for i in 0..moves.len {
            let mv = moves.moves[i];
            scores[i] = MaybeUninit::new(if mv == probe.best_move { i32::MAX } else { mvv_lva(board, mv) });
        }
        // SAFETY: only slots below moves.len are read, and those were written above.
        let score_of = |scores: &[MaybeUninit<i32>; MAX_MOVES], i: usize| unsafe { scores[i].assume_init() };

        let mut best_move = Move::NULL;

        for i in 0..moves.len {
            // Selection sort step: the best remaining move is often enough for a cutoff.
            let mut best = i;
            let mut best_score = score_of(&scores, i);
            for j in i + 1..moves.len {
                let s = score_of(&scores, j);
                if s > best_score {
                    best = j;
                    best_score = s;
                }
            }
            moves.moves.swap(i, best);
            scores.swap(i, best);
            let mv = moves.moves[i];

            if !in_check && mv.is_capture() {
                // Delta pruning: even winning the piece for free does not reach alpha.
                if !mv.is_promotion() && stand_pat + PIECE_VALUE[mv.captured()] + DELTA_MARGIN <= alpha {
                    continue;
                }

                // SEE pruning: skip captures that lose material.
                if loses_material(&self.ctx, board, mv) {
                    continue;
                }
            }

            let state = self.make_move(board, mv);
            self.transposition_table.prefetch(board.hash);
            let score = -self.quiescence(board, ply + 1, -beta, -alpha);
            self.unmake_move(board, mv, state);

            if self.aborted {
                return 0;
            }

            if score >= beta {
                self.transposition_table.store(board.hash, 0, score, Bound::Lower, mv, ply, eval);
                return score;
            }

            if score > alpha {
                alpha = score;
                best_move = mv;
            }
        }

        // In check, if every evasion was searched and alpha was never raised, alpha
        // is still a correct upper bound, because the best evasion scored at most alpha.
        self.store_qsearch(board.hash, alpha, alpha_original, beta, best_move, ply, eval);
        alpha
    }

    #[allow(clippy::too_many_arguments)]
    fn store_qsearch(&mut self, hash: u64, score: i32, alpha_original: i32, beta: i32, best_move: Move, ply: i32, eval: Option<i32>) {
        let bound = if score <= alpha_original { Bound::Upper } else if score >= beta { Bound::Lower } else { Bound::Exact };
        self.transposition_table.store(hash, 0, score, bound, best_move, ply, eval);
    }

    /// Counts the node and checks the limits every `CHECK_INTERVAL` nodes.
    /// Returns true if the search has to be aborted.
    #[inline(always)]
    fn check_limits(&mut self) -> bool {
        self.nodes += 1;
        if self.nodes & (CHECK_INTERVAL - 1) == 0 {
            if self.helper {
                self.helper_nodes.fetch_add(CHECK_INTERVAL, Ordering::Relaxed);
            }
            if self.should_stop() {
                self.aborted = true;
            }
        }
        self.aborted
    }

    #[inline(always)]
    fn should_stop(&mut self) -> bool {
        if self.stop.load(Ordering::Relaxed) {
            return true;
        }

        if let Some(nodes) = self.search_limits.nodes {
            if self.nodes >= nodes {
                return true;
            }
        }

        if let Some(movetime) = self.search_limits.movetime {
            if self.start_time.elapsed().as_millis() >= movetime.into() {
                return true;
            }
        }

        false
    }

    /// Prints the UCI "info" line of a finished iteration.
    fn report(&self, board: &mut Board, depth: i32, result: &SearchResult) {
        if !self.print_info {
            return;
        }

        let elapsed = self.start_time.elapsed().as_millis() as u64;
        let (score_cp, score_mate) = if result.score >= MATE - MAX_PLY {
            (None, Some((MATE - result.score + 1) / 2))
        } else if result.score <= -MATE + MAX_PLY {
            (None, Some(-(MATE + result.score) / 2))
        } else {
            (Some(result.score), None)
        };

        let nodes = self.nodes + self.helper_nodes.load(Ordering::Relaxed);
        let info = InfoLine {
            depth: Some(depth as u32),
            score_cp,
            score_mate,
            nodes: Some(nodes),
            nps: Some(nodes * 1000 / elapsed.max(1)),
            time: Some(elapsed),
            pv: self.principal_variation(board, depth as usize),
        };
        println!("{}", UciResponse::Info(info));
    }

    /// Follows the best moves stored in the TT, starting at the root.
    fn principal_variation(&self, board: &mut Board, max_len: usize) -> Vec<String> {
        let mut pv = Vec::new();
        let mut played = Vec::new();

        while pv.len() < max_len {
            let mv = self.transposition_table.probe(board.hash, 0, 0, -INF, INF).best_move;
            let mut moves = MoveList::default();
            generate_legal_moves(&self.ctx, board, &mut moves);
            // Also guards against hash collisions.
            if mv.is_null() || !moves.moves[..moves.len].contains(&mv) {
                break;
            }

            pv.push(mv.to_uci());
            played.push((mv, board.make_move(mv)));

            if board.is_repetition() {
                break;
            }
        }

        while let Some((mv, state)) = played.pop() {
            board.unmake_move(mv, state);
        }
        pv
    }
}

/// The moves of `slots`, all of which were written.
#[inline(always)]
fn initialized(slots: &[MaybeUninit<Move>]) -> &[Move] {
    // SAFETY: MaybeUninit<Move> has the layout of Move, and the callers only pass slots
    // they wrote (tried[..quiet_count] and tried[capture_start..] in `search`).
    unsafe { &*(slots as *const [MaybeUninit<Move>] as *const [Move]) }
}

#[inline(always)]
fn in_check(ctx: &Ctx, board: &Board) -> bool {
    let king_sq = board.pieces[board.side_to_move][KING].trailing_zeros() as usize;
    is_attacked(ctx, board, king_sq, board.side_to_move ^ 1, board.occupied)
}

/// Late move reductions by [depth][move number]: 0.75 + ln(depth) * ln(move number) / 2.25.
fn reduction_table() -> [[i32; 64]; 64] {
    let mut table = [[0; 64]; 64];
    for (depth, row) in table.iter_mut().enumerate().skip(1) {
        for (moves, reduction) in row.iter_mut().enumerate().skip(1) {
            *reduction = (0.75 + (depth as f64).ln() * (moves as f64).ln() / 2.25) as i32;
        }
    }
    table
}

/// The side to move has a piece other than pawns and king.
#[inline(always)]
fn has_pieces(board: &Board) -> bool {
    let pieces = &board.pieces[board.side_to_move];
    pieces[KNIGHT] | pieces[BISHOP] | pieces[ROOK] | pieces[QUEEN] != 0
}

fn is_checkmate(ctx: &Ctx, board: &Board) -> bool {
    if !in_check(ctx, board) {
        return false;
    }
    let mut moves = MoveList::default();
    generate_legal_moves(ctx, board, &mut moves);
    moves.len == 0
}

/// Most valuable victim / least valuable attacker. Quiet moves (only searched in check) get 0.
#[inline(always)]
fn mvv_lva(board: &Board, mv: Move) -> i32 {
    let mut score = 0;
    if mv.is_capture() {
        let attacker = mailbox_piece(board.mailbox[mv.from()]) as i32;
        score += 1_000 + 8 * mv.captured() as i32 - attacker;
    }
    if mv.is_promotion() {
        score += 2_000 + mv.promoted() as i32;
    }
    score
}
