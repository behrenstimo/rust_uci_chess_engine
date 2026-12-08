use std::mem::MaybeUninit;

use crate::{
    board::{mailbox_piece, Board},
    constants::*,
    context::Ctx,
    movegen::{
        attacks::{KING_ATTACKS, KNIGHT_ATTACKS, PAWN_ATTACKS},
        moves::{Move, MoveList},
    },
};

pub struct SearchHeuristics {
    pub killers: [[Move; 2]; MAX_PLY as usize],
    pub history: [[[i32; 64]; 6]; 2],
    pub countermoves: Vec<Move>,
    // [previous piece][previous destination][side][piece][destination]
    pub continuation: Vec<i16>,
    pub capture_history: [[[i32; 64]; 6]; 6],
}

impl SearchHeuristics {
    pub fn new() -> Self {
        Self {
            killers: [[Move::NULL; 2]; MAX_PLY as usize],
            history: [[[0; 64]; 6]; 2],
            countermoves: vec![Move::NULL; 2 * 6 * 64],
            continuation: vec![0; 6 * 64 * 2 * 6 * 64],
            capture_history: [[[0; 64]; 6]; 6],
        }
    }

    /// Killers only make sense within one search.
    pub fn clear_killers(&mut self) {
        self.killers = [[Move::NULL; 2]; MAX_PLY as usize];
    }

    /// Piece and destination of the previous move, as it stands on the board now.
    #[inline(always)]
    pub(crate) fn previous(board: &Board, previous_move: Move) -> Option<(usize, usize)> {
        if previous_move.is_null() {
            None
        } else {
            Some((mailbox_piece(board.mailbox[previous_move.to()]), previous_move.to()))
        }
    }

    pub fn countermove(&self, board: &Board, previous_move: Move) -> Move {
        Self::previous(board, previous_move).map_or(Move::NULL, |(piece, to)| {
            self.countermoves[countermove_index(board.side_to_move, piece, to)]
        })
    }

    /// History plus continuation history of a quiet move (how often it caused cutoffs).
    #[inline(always)]
    pub fn quiet_score(&self, board: &Board, mv: Move, previous: Option<(usize, usize)>) -> i32 {
        let side = board.side_to_move;
        let piece = mailbox_piece(board.mailbox[mv.from()]);
        let continuation = previous.map_or(0, |(prev_piece, prev_to)| {
            self.continuation[continuation_index(prev_piece, prev_to, side, piece, mv.to())] as i32
        });
        self.history[side][piece][mv.to()] + continuation
    }

    /// A quiet move caused a beta cutoff: reward it, punish the quiet moves tried before it.
    pub fn update_quiet(&mut self, board: &Board, ply: usize, depth: i32, best: Move, tried: &[Move], previous_move: Move) {
        let side = board.side_to_move;
        let bonus = history_bonus(depth);

        let killers = &mut self.killers[ply];
        if killers[0] != best {
            killers[1] = killers[0];
            killers[0] = best;
        }

        let previous = Self::previous(board, previous_move);
        if let Some((piece, to)) = previous {
            self.countermoves[countermove_index(side, piece, to)] = best;
        }

        for &mv in tried.iter().chain(std::iter::once(&best)) {
            let delta = if mv == best { bonus } else { -bonus };
            let piece = mailbox_piece(board.mailbox[mv.from()]);
            apply_gravity(&mut self.history[side][piece][mv.to()], delta);

            if let Some((prev_piece, prev_to)) = previous {
                let entry = &mut self.continuation[continuation_index(prev_piece, prev_to, side, piece, mv.to())];
                let mut value = *entry as i32;
                apply_gravity(&mut value, delta);
                *entry = value as i16;
            }
        }
    }

    /// A capture caused a beta cutoff: reward it, punish the captures tried before it.
    pub fn update_capture(&mut self, board: &Board, depth: i32, best: Move, tried: &[Move]) {
        let bonus = history_bonus(depth);
        for &mv in tried.iter().chain(std::iter::once(&best)) {
            let delta = if mv == best { bonus } else { -bonus };
            let piece = mailbox_piece(board.mailbox[mv.from()]);
            apply_gravity(&mut self.capture_history[piece][mv.captured()][mv.to()], delta);
        }
    }
}

#[inline(always)]
fn history_bonus(depth: i32) -> i32 {
    (32 * depth * depth).min(1_600)
}

/// Moves `entry` by `delta` while keeping it within +-HISTORY_MAX
/// (large values change less, so the table adapts to new information).
#[inline(always)]
fn apply_gravity(entry: &mut i32, delta: i32) {
    *entry += delta - *entry * delta.abs() / HISTORY_MAX;
}

#[inline(always)]
fn countermove_index(side: usize, previous_piece: usize, previous_to: usize) -> usize {
    (side * 6 + previous_piece) * 64 + previous_to
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum Stage {
    TtMove,
    ScoreCaptures,
    GoodCaptures,
    Killer1,
    Killer2,
    Countermove,
    ScoreQuiets,
    Quiets,
    BadCaptures,
    Done,
}

/// Returns the legal moves one by one, the most promising first. The moves are sorted
/// in place and only scored when their stage is reached, so a cutoff by the TT move
/// or a capture skips the work for the remaining moves.
pub struct MovePicker<'a> {
    moves: &'a mut MoveList,
    /// Only the slots of moves already scored are initialized (no need to clear all of them per node).
    scores: [MaybeUninit<i32>; MAX_MOVES],
    tt_move: Move,
    killers: [Move; 2],
    countermove: Move,
    previous: Option<(usize, usize)>,
    stage: Stage,
    /// Captures and promotions are moved to `moves[..noisy_end]`, the quiet moves follow.
    noisy_end: usize,
    /// Next move to look at in the current stage.
    current: usize,
    /// Losing captures are collected in `moves[..bad_end]`, slots that were already returned.
    bad_end: usize,
    /// Set by `skip_quiets`: no more quiet moves (killers and countermove included).
    skip_quiets: bool,
}

impl<'a> MovePicker<'a> {
    pub fn new(
        board: &Board,
        moves: &'a mut MoveList,
        tt_move: Move,
        killers: [Move; 2],
        countermove: Move,
        previous_move: Move,
    ) -> Self {
        let tt_move = if tt_move != Move::NULL && moves.moves[..moves.len].contains(&tt_move) {
            tt_move
        } else {
            Move::NULL
        };
        Self {
            moves,
            scores: [const { MaybeUninit::uninit() }; MAX_MOVES],
            tt_move,
            killers,
            countermove,
            previous: SearchHeuristics::previous(board, previous_move),
            stage: Stage::TtMove,
            noisy_end: 0,
            current: 0,
            bad_end: 0,
            skip_quiets: false,
        }
    }

    /// Only the remaining captures are returned from now on (pruning of quiet moves).
    pub fn skip_quiets(&mut self) {
        self.skip_quiets = true;
    }

    pub fn next(&mut self, ctx: &Ctx, board: &Board, heuristics: &SearchHeuristics) -> Option<Move> {
        loop {
            if self.skip_quiets
                && matches!(self.stage, Stage::Killer1 | Stage::Killer2 | Stage::Countermove | Stage::ScoreQuiets | Stage::Quiets)
            {
                self.current = 0;
                self.stage = Stage::BadCaptures;
            }
            match self.stage {
                Stage::TtMove => {
                    self.stage = Stage::ScoreCaptures;
                    if self.tt_move != Move::NULL {
                        return Some(self.tt_move);
                    }
                }
                Stage::ScoreCaptures => {
                    let mut end = 0;
                    for i in 0..self.moves.len {
                        let mv = self.moves.moves[i];
                        if mv.is_capture() || mv.is_promotion() {
                            self.moves.moves.swap(end, i);
                            self.scores[end] = MaybeUninit::new(capture_score(board, heuristics, mv));
                            end += 1;
                        }
                    }
                    self.noisy_end = end;
                    self.stage = Stage::GoodCaptures;
                }
                Stage::GoodCaptures => {
                    if self.current == self.noisy_end {
                        self.stage = Stage::Killer1;
                        continue;
                    }
                    let mv = self.pick_best(self.noisy_end);
                    if mv == self.tt_move {
                        continue;
                    }
                    if !mv.is_promotion() && loses_material(ctx, board, mv) {
                        self.moves.moves[self.bad_end] = mv;
                        self.bad_end += 1;
                        continue;
                    }
                    return Some(mv);
                }
                Stage::Killer1 => {
                    self.stage = Stage::Killer2;
                    let killer = self.killers[0];
                    if killer != self.tt_move && self.is_quiet_move(killer) {
                        return Some(killer);
                    }
                }
                Stage::Killer2 => {
                    self.stage = Stage::Countermove;
                    let killer = self.killers[1];
                    if killer != self.tt_move && killer != self.killers[0] && self.is_quiet_move(killer) {
                        return Some(killer);
                    }
                }
                Stage::Countermove => {
                    self.stage = Stage::ScoreQuiets;
                    let counter = self.countermove;
                    if counter != self.tt_move
                        && counter != self.killers[0]
                        && counter != self.killers[1]
                        && self.is_quiet_move(counter)
                    {
                        return Some(counter);
                    }
                }
                Stage::ScoreQuiets => {
                    for i in self.noisy_end..self.moves.len {
                        self.scores[i] = MaybeUninit::new(heuristics.quiet_score(board, self.moves.moves[i], self.previous));
                    }
                    self.current = self.noisy_end;
                    self.stage = Stage::Quiets;
                }
                Stage::Quiets => {
                    if self.current == self.moves.len {
                        self.current = 0;
                        self.stage = Stage::BadCaptures;
                        continue;
                    }
                    let mv = self.pick_best(self.moves.len);
                    // TT move, killers and countermove were already returned.
                    if mv != self.tt_move && mv != self.killers[0] && mv != self.killers[1] && mv != self.countermove {
                        return Some(mv);
                    }
                }
                Stage::BadCaptures => {
                    if self.current == self.bad_end {
                        self.stage = Stage::Done;
                        continue;
                    }
                    self.current += 1;
                    return Some(self.moves.moves[self.current - 1]);
                }
                Stage::Done => return None,
            }
        }
    }

    /// Selection sort step: moves the best scored move of `current..end` to `current` and returns it.
    /// All moves in `current..end` are scored (by the stage that started).
    #[inline(always)]
    fn pick_best(&mut self, end: usize) -> Move {
        // SAFETY: the slots current..end were written when their stage started, and swaps
        // only exchange slots within that range.
        let score = |scores: &[MaybeUninit<i32>; MAX_MOVES], i: usize| unsafe { scores[i].assume_init() };
        let mut best = self.current;
        let mut best_score = score(&self.scores, best);
        for i in self.current + 1..end {
            let s = score(&self.scores, i);
            if s > best_score {
                best = i;
                best_score = s;
            }
        }
        self.moves.moves.swap(self.current, best);
        self.scores.swap(self.current, best);
        self.current += 1;
        self.moves.moves[self.current - 1]
    }

    /// Killers and countermoves come from other positions: only use them if they are legal quiet moves here.
    #[inline(always)]
    fn is_quiet_move(&self, mv: Move) -> bool {
        mv != Move::NULL && self.moves.moves[self.noisy_end..self.moves.len].contains(&mv)
    }
}

/// Most valuable victim first; the capture history only reorders captures of similar value.
#[inline(always)]
fn capture_score(board: &Board, heuristics: &SearchHeuristics, mv: Move) -> i32 {
    let mut score = 0;
    if mv.is_capture() {
        let piece = mailbox_piece(board.mailbox[mv.from()]);
        score += PIECE_VALUE[mv.captured()] + heuristics.capture_history[piece][mv.captured()][mv.to()] / 16;
    }
    if mv.is_promotion() {
        score += PROMOTION_BONUS + PIECE_VALUE[mv.promoted()];
    }
    score
}

/// SEE < 0. Taking a piece worth at least as much as the attacker can never lose material,
/// and a (legal) king capture can not be answered, so SEE is only needed otherwise.
#[inline(always)]
pub(crate) fn loses_material(ctx: &Ctx, board: &Board, mv: Move) -> bool {
    let attacker = mailbox_piece(board.mailbox[mv.from()]);
    attacker != KING && PIECE_VALUE[attacker] > PIECE_VALUE[mv.captured()] && see(ctx, board, mv) < 0
}

/// SEE < `threshold`. The exchange wins at most what the move captures (the opponent need
/// not recapture) and loses at most the piece it puts on the target square back (the
/// mover need not continue), so SEE is only computed if the threshold lies in between.
#[inline(always)]
pub(crate) fn see_below(ctx: &Ctx, board: &Board, mv: Move, threshold: i32) -> bool {
    let placed = if mv.is_promotion() { mv.promoted() } else { mailbox_piece(board.mailbox[mv.from()]) };
    let mut gained = if mv.is_capture() { PIECE_VALUE[mv.captured()] } else { 0 };
    if mv.is_promotion() {
        gained += PIECE_VALUE[placed] - PIECE_VALUE[PAWN];
    }
    if gained - PIECE_VALUE[placed] >= threshold {
        return false;
    }
    if gained < threshold {
        return true;
    }
    see(ctx, board, mv) < threshold
}

/// Static exchange evaluation: material balance of the capture sequence on `mv.to()`
/// (for a quiet move: what the opponent wins by capturing the moved piece).
/// Both sides capture with their least valuable piece and may stop at any point.
pub(crate) fn see(ctx: &Ctx, board: &Board, mv: Move) -> i32 {
    let us = board.side_to_move;
    let to = mv.to();
    let from = mv.from();
    let pieces = &board.pieces;
    let moving_piece = mailbox_piece(board.mailbox[from]);
    let placed_piece = if mv.is_promotion() { mv.promoted() } else { moving_piece };

    let mut gain = [0i32; 32];
    let mut occupied = board.occupied & !(1u64 << from);
    if mv.is_capture() {
        let (captured_square, captured_piece) = if mv.is_en_passant() {
            (if us == WHITE { to - 8 } else { to + 8 }, PAWN)
        } else {
            (to, mv.captured())
        };
        occupied &= !(1u64 << captured_square);
        gain[0] = PIECE_VALUE[captured_piece];
    }
    if mv.is_promotion() {
        gain[0] += PIECE_VALUE[placed_piece] - PIECE_VALUE[PAWN];
    }
    occupied |= 1u64 << to;

    // Pieces of both sides attacking `to`. A piece that captures leaves `occupied`, and
    // only the sliders behind it can be uncovered, so the attackers are updated, not recomputed.
    let diagonal = pieces[WHITE][BISHOP] | pieces[WHITE][QUEEN] | pieces[BLACK][BISHOP] | pieces[BLACK][QUEEN];
    let orthogonal = pieces[WHITE][ROOK] | pieces[WHITE][QUEEN] | pieces[BLACK][ROOK] | pieces[BLACK][QUEEN];
    let mut attackers = (pieces[WHITE][PAWN] & PAWN_ATTACKS[BLACK][to]
        | pieces[BLACK][PAWN] & PAWN_ATTACKS[WHITE][to]
        | (pieces[WHITE][KNIGHT] | pieces[BLACK][KNIGHT]) & KNIGHT_ATTACKS[to]
        | (pieces[WHITE][KING] | pieces[BLACK][KING]) & KING_ATTACKS[to]
        | diagonal & ctx.magic.bishop_attacks(to, occupied)
        | orthogonal & ctx.magic.rook_attacks(to, occupied))
        & occupied;

    let mut side = us ^ 1;
    let mut occupant = placed_piece;
    let mut depth = 0usize;
    while depth + 1 < gain.len() {
        let side_attackers = attackers & board.by_color[side];
        if side_attackers == 0 {
            break;
        }
        let mut piece = PAWN;
        while side_attackers & pieces[side][piece] == 0 {
            piece += 1;
        }
        let square = (side_attackers & pieces[side][piece]).trailing_zeros();

        depth += 1;
        gain[depth] = PIECE_VALUE[occupant] - gain[depth - 1];
        occupied &= !(1u64 << square);
        // Pawns, bishops, queens and kings attack along diagonals, rooks, queens and kings along lines.
        if piece != KNIGHT && piece != ROOK {
            attackers |= diagonal & ctx.magic.bishop_attacks(to, occupied);
        }
        if piece == ROOK || piece == QUEEN || piece == KING {
            attackers |= orthogonal & ctx.magic.rook_attacks(to, occupied);
        }
        attackers &= occupied;
        occupant = piece;
        side ^= 1;
    }
    while depth > 0 {
        depth -= 1;
        gain[depth] = -(-gain[depth]).max(gain[depth + 1]);
    }
    gain[0]
}

#[inline(always)]
pub(crate) fn continuation_index(
    previous_piece: usize,
    previous_to: usize,
    side: usize,
    piece: usize,
    to: usize,
) -> usize {
    ((((previous_piece * 64 + previous_to) * 2 + side) * 6 + piece) * 64) + to
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::movegen::generate_legal_moves;

    fn legal(ctx: &Ctx, board: &Board) -> MoveList {
        let mut moves = MoveList::default();
        generate_legal_moves(ctx, board, &mut moves);
        moves
    }

    fn find(moves: &MoveList, uci: &str) -> Move {
        moves.moves[..moves.len].iter().copied().find(|m| m.to_uci() == uci).unwrap()
    }

    fn pick_all(ctx: &Ctx, board: &Board, moves: &MoveList, tt: Move, killers: [Move; 2], counter: Move, h: &SearchHeuristics) -> Vec<Move> {
        let mut moves = MoveList { moves: moves.moves, len: moves.len };
        let mut picker = MovePicker::new(board, &mut moves, tt, killers, counter, Move::NULL);
        let mut picked = Vec::new();
        while let Some(mv) = picker.next(ctx, board, h) {
            picked.push(mv);
        }
        picked
    }

    #[test]
    fn picker_returns_every_legal_move_once() {
        let ctx = Ctx::init();
        let h = SearchHeuristics::new();
        for fen in [
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
            "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
            "8/8/1k6/2b5/2pP4/8/5K2/8 b - d3 0 1",
        ] {
            let board = Board::from_fen(fen);
            let moves = legal(&ctx, &board);
            let all = &moves.moves[..moves.len];
            let quiet: Vec<Move> = all.iter().copied().filter(|m| !m.is_capture() && !m.is_promotion()).collect();
            let capture = all.iter().copied().find(|m| m.is_capture()).unwrap_or(Move::NULL);
            let illegal = Move::new(0, 63, QUIET, 0);

            // Various (also invalid or duplicate) TT moves, killers and countermoves.
            let cases = [
                (Move::NULL, [Move::NULL; 2], Move::NULL),
                (all[0], [quiet[0], quiet[1]], quiet[2]),
                (quiet[0], [quiet[0], illegal], quiet[0]),
                (illegal, [capture, quiet[1]], capture),
                (capture, [quiet[3], quiet[3]], quiet[3]),
            ];
            for (tt, killers, counter) in cases {
                let mut picked: Vec<u32> = pick_all(&ctx, &board, &moves, tt, killers, counter, &h).iter().map(|m| m.0).collect();
                let mut expected: Vec<u32> = all.iter().map(|m| m.0).collect();
                picked.sort_unstable();
                expected.sort_unstable();
                assert_eq!(picked, expected, "{fen}");
            }
        }
    }

    #[test]
    fn picker_order() {
        let ctx = Ctx::init();
        let mut h = SearchHeuristics::new();
        // Rxd5 wins the queen, Rxa5 loses the rook for a knight (b6xa5), the rest is quiet.
        let board = Board::from_fen("4k3/8/1p6/n2q4/8/8/8/R2RK3 w - - 0 1");
        let moves = legal(&ctx, &board);
        let tt = find(&moves, "e1e2");
        let killer = find(&moves, "a1a2");
        let counter = find(&moves, "d1c1");
        let good_quiet = find(&moves, "e1f1");
        h.history[WHITE][KING][good_quiet.to()] = 1_000;

        let picked = pick_all(&ctx, &board, &moves, tt, [killer, Move::NULL], counter, &h);
        let uci: Vec<String> = picked.iter().map(|m| m.to_uci()).collect();
        assert_eq!(uci[0], "e1e2"); // TT move
        assert_eq!(uci[1], "d1d5"); // winning capture (queen)
        assert_eq!(uci[2], "a1a2"); // killer
        assert_eq!(uci[3], "d1c1"); // countermove
        assert_eq!(uci[4], "e1f1"); // best history
        assert_eq!(uci.last().unwrap(), "a1a5"); // losing capture (SEE < 0) last
    }

    #[test]
    fn heuristic_updates() {
        let ctx = Ctx::init();
        let mut h = SearchHeuristics::new();
        let mut board = Board::startpos();
        let previous = find(&legal(&ctx, &board), "e2e4");
        board.make_move(previous);

        let moves = legal(&ctx, &board);
        let best = find(&moves, "g8f6");
        let tried = [find(&moves, "a7a6"), find(&moves, "h7h6")];

        h.update_quiet(&board, 3, 4, best, &tried, previous);
        assert_eq!(h.killers[3], [best, Move::NULL]);
        assert_eq!(h.countermove(&board, previous), best);
        assert!(h.history[BLACK][KNIGHT][best.to()] > 0);
        assert!(h.history[BLACK][PAWN][tried[0].to()] < 0);
        let cont = continuation_index(PAWN, previous.to(), BLACK, KNIGHT, best.to());
        assert!(h.continuation[cont] > 0);

        // Same killer again does not fill both slots; a new one shifts the old one.
        h.update_quiet(&board, 3, 4, best, &[], previous);
        assert_eq!(h.killers[3], [best, Move::NULL]);
        h.update_quiet(&board, 3, 4, tried[0], &[], previous);
        assert_eq!(h.killers[3], [tried[0], best]);

        // History stays bounded.
        for _ in 0..10_000 {
            h.update_quiet(&board, 3, 20, best, &tried, previous);
        }
        assert!(h.history[BLACK][KNIGHT][best.to()] <= HISTORY_MAX);
        assert!(h.history[BLACK][PAWN][tried[0].to()] >= -HISTORY_MAX);
        assert!(h.continuation[cont] as i32 <= HISTORY_MAX);

        h.clear_killers();
        assert_eq!(h.killers[3], [Move::NULL; 2]);
    }

    #[test]
    fn capture_history_update() {
        let ctx = Ctx::init();
        let mut h = SearchHeuristics::new();
        let board = Board::from_fen("4k3/8/8/r2q4/8/8/8/R2RK3 w - - 0 1");
        let moves = legal(&ctx, &board);
        let best = find(&moves, "d1d5");
        let tried = find(&moves, "a1a5");
        h.update_capture(&board, 5, best, &[tried]);
        assert!(h.capture_history[ROOK][QUEEN][best.to()] > 0);
        assert!(h.capture_history[ROOK][ROOK][tried.to()] < 0);
    }

    fn see_of(ctx: &Ctx, fen: &str, uci: &str) -> i32 {
        let board = Board::from_fen(fen);
        let mut moves = MoveList::default();
        generate_legal_moves(ctx, &board, &mut moves);
        let mv: Move = moves.moves[..moves.len].iter().copied().find(|m| m.to_uci() == uci)
            .unwrap_or_else(|| panic!("{uci} not legal in {fen}"));
        see(ctx, &board, mv)
    }

    /// The previous SEE implementation (attackers recomputed at every step), as a reference.
        /// Static exchange evaluation: material balance of the capture sequence on `mv.to()`
    /// (for a quiet move: what the opponent wins by capturing the moved piece).
    fn see_reference(ctx: &Ctx, board: &Board, mv: Move) -> i32 {
        let us = board.side_to_move;
        let them = us ^ 1;
        let to = mv.to();
        let from = mv.from();
        let mut pieces = board.pieces;
        let mut occupied = board.occupied;
        let moving_piece = mailbox_piece(board.mailbox[from]);
        let placed_piece = if mv.is_promotion() {
            mv.promoted()
        } else {
            moving_piece
        };
        let captured_square = if mv.is_en_passant() {
            if us == WHITE {
                to - 8
            } else {
                to + 8
            }
        } else {
            to
        };
        let captured_piece = if mv.is_en_passant() {
            PAWN
        } else {
            mv.captured()
        };
        let captured_value = if mv.is_capture() { PIECE_VALUE[captured_piece] } else { 0 };
        let mut gain = [0i32; 32];
        gain[0] = captured_value
            + if mv.is_promotion() {
                PIECE_VALUE[placed_piece] - PIECE_VALUE[PAWN]
            } else {
                0
            };

        pieces[us][moving_piece] &= !(1u64 << from);
        if mv.is_capture() {
            pieces[them][captured_piece] &= !(1u64 << captured_square);
            occupied &= !(1u64 << captured_square);
        }
        pieces[us][placed_piece] |= 1u64 << to;
        occupied &= !(1u64 << from);
        occupied |= 1u64 << to;

        let mut side = them;
        let mut occupant_side = us;
        let mut occupant_piece = placed_piece;
        let mut depth = 0usize;
        while depth + 1 < gain.len() {
            let attackers = attackers_to(ctx, &pieces, to, occupied, side);
            let Some((attacker_square, attacker_piece)) =
                least_valuable_attacker(attackers, &pieces[side])
            else {
                break;
            };
            depth += 1;
            gain[depth] = PIECE_VALUE[occupant_piece] - gain[depth - 1];
            pieces[occupant_side][occupant_piece] &= !(1u64 << to);
            pieces[side][attacker_piece] &= !(1u64 << attacker_square);
            pieces[side][attacker_piece] |= 1u64 << to;
            occupied &= !(1u64 << attacker_square);
            occupant_side = side;
            occupant_piece = attacker_piece;
            side ^= 1;
        }
        while depth > 0 {
            depth -= 1;
            gain[depth] = -(-gain[depth]).max(gain[depth + 1]);
        }
        gain[0]
    }

    fn attackers_to(
        ctx: &Ctx,
        pieces: &[[u64; 6]; 2],
        square: usize,
        occupied: u64,
        side: usize,
    ) -> u64 {
        let bishops = pieces[side][BISHOP] | pieces[side][QUEEN];
        let rooks = pieces[side][ROOK] | pieces[side][QUEEN];
        pieces[side][PAWN] & PAWN_ATTACKS[side ^ 1][square]
            | pieces[side][KNIGHT] & KNIGHT_ATTACKS[square]
            | bishops & ctx.magic.bishop_attacks(square, occupied)
            | rooks & ctx.magic.rook_attacks(square, occupied)
            | pieces[side][KING] & KING_ATTACKS[square]
    }

    fn least_valuable_attacker(attackers: u64, pieces: &[u64; 6]) -> Option<(usize, usize)> {
        for piece in PAWN..=KING {
            let candidates = attackers & pieces[piece];
            if candidates != 0 {
                return Some((candidates.trailing_zeros() as usize, piece));
            }
        }
        None
    }

    #[test]
    fn see_matches_reference_implementation() {
        let ctx = Ctx::init();
        let mut seed = 0x9E37_79B9_7F4A_7C15u64;
        let mut random = move |n: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % n as u64) as usize
        };
        let mut compared = 0;
        for fen in [
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
            "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
            "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
        ] {
            // Random games from each position; every legal move of every position is compared.
            for _ in 0..40 {
                let mut board = Board::from_fen(fen);
                for _ in 0..60 {
                    let moves = legal(&ctx, &board);
                    if moves.len == 0 {
                        break;
                    }
                    for &mv in &moves.moves[..moves.len] {
                        assert_eq!(see(&ctx, &board, mv), see_reference(&ctx, &board, mv), "{} {}", board_fen(&board), mv.to_uci());
                        let value = see(&ctx, &board, mv);
                        for threshold in [-500, -360, -300, -100, -60, 0, 1, 100, 300] {
                            assert_eq!(see_below(&ctx, &board, mv, threshold), value < threshold);
                        }
                        compared += 1;
                    }
                    board.make_move(moves.moves[random(moves.len)]);
                }
            }
        }
        assert!(compared > 100_000, "{compared}");
    }

    fn board_fen(board: &Board) -> String {
        format!("{board}")
    }

    #[test]
    fn static_exchange_evaluation() {
        let ctx = Ctx::init();
        // Undefended piece.
        assert_eq!(see_of(&ctx, "4k3/8/8/3r4/8/8/8/3RK3 w - - 0 1", "d1d5"), 500);
        // Pawn takes knight, pawn recaptures: +320 -100.
        assert_eq!(see_of(&ctx, "4k3/8/4p3/3n4/4P3/8/8/4K3 w - - 0 1", "e4d5"), 220);
        // Queen takes pawn defended by a pawn: +100 -900.
        assert_eq!(see_of(&ctx, "4k3/8/2p5/3p4/8/8/8/3QK3 w - - 0 1", "d1d5"), -800);
        // Rook takes defended rook: +500 -500.
        assert_eq!(see_of(&ctx, "3rk3/8/8/3r4/8/8/8/3RK3 w - - 0 1", "d1d5"), 0);
        // X-ray: second rook behind the first one wins the exchange back.
        assert_eq!(see_of(&ctx, "3rk3/8/8/3p4/8/8/3R4/3RK3 w - - 0 1", "d2d5"), 100);
        // Knight takes pawn defended by the queen: the queen recaptures safely.
        assert_eq!(see_of(&ctx, "4k3/3q4/8/3p4/8/4N3/8/4K3 w - - 0 1", "e3d5"), 100 - 320);
        // En passant.
        assert_eq!(see_of(&ctx, "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1", "e5d6"), 100);
        // Capture-promotion: wins rook + (queen - pawn).
        assert_eq!(see_of(&ctx, "1r2k3/P7/8/8/8/8/8/4K3 w - - 0 1", "a7b8q"), 500 + 900 - 100);
        // Quiet move to a safe square, and next to a pawn that takes the rook.
        assert_eq!(see_of(&ctx, "4k3/8/8/8/8/8/8/3RK3 w - - 0 1", "d1d5"), 0);
        assert_eq!(see_of(&ctx, "4k3/8/4p3/8/8/8/8/3RK3 w - - 0 1", "d1d5"), -500);
    }
}
