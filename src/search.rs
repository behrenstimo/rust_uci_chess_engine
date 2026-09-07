mod evaluation_result;
mod transposition_table;
mod move_picker;

use std::cmp::max;

use crate::{board::Board, constants::*, context::Ctx, engine::SearchResult, evaluation::Evaluation, movegen::{moves::{Move, MoveList}, *}, search::transposition_table::{Bound, TranspositionTable}, uci::GoParams};

pub struct Search {
    pub ctx: Ctx,
    transposition_table: TranspositionTable,
}

impl Search {

    pub fn init() -> Self {
        Self { ctx: Ctx::init(), transposition_table: TranspositionTable::new(2 << 20) }
    }

    pub fn find_best_move(&mut self, board: &mut Board, params: &GoParams) -> SearchResult {
        let mut result = self.search_root(board, MAX_DEPTH);

        //for depth in 2..=MAX_DEPTH {
        //    result = self.search_root(board, depth);
        //}

        let score = result.score;
        println!("Score: {score}");
        result
    }

    fn search_root(&mut self, board: &mut Board, depth: i32) -> SearchResult {
        let mut best_move = Move::NULL;
        let mut alpha = -INF;
        let beta = INF;
        let mut moves = MoveList::default();
        generate_legal_moves(&self.ctx, board, &mut moves);

        for mv in moves.moves[0..moves.len].iter().copied() {
            let state = board.make_move(mv);
            let score = -self.search(board, depth - 1, 1, -beta, -alpha);
            board.unmake_move(mv, state);

            if score > alpha {
                alpha = score;
                best_move = mv;

                if alpha >= beta {
                    break;
                }
            }
        }

        SearchResult { best_move: best_move.to_uci(), ponder_move: None, score: alpha }
    }

    fn search(&mut self, board: &mut Board, depth: i32, ply: i32, mut alpha: i32, beta: i32) -> i32 {
        if depth == 0 {
            return self.quiescence(board, ply, alpha, beta);
        }
        
        let alpha_original = alpha;
        let probe = self.transposition_table.probe(board.hash, depth, ply, alpha, beta);
        if let Some(score) = probe.cutoff {
            return score;
        }

        let mut moves = MoveList::default();
        generate_legal_moves(&self.ctx, board, &mut moves);

        if moves.len == 0 {
            if is_attacked(&self.ctx, board, board.pieces[board.side_to_move][KING].trailing_zeros() as usize, board.side_to_move ^ 1, board.occupied) {
                return - MATE + ply;
            } else {
                return 0;
            }
        }

        let mut best_move = Move::NULL;
        let mut best_score: i32 = -INF;

        for mv in moves.moves[0..moves.len].iter().copied() {
            let state = board.make_move(mv);
            let score = -self.search(board, depth - 1, ply + 1, -beta, -alpha);
            board.unmake_move(mv, state);

            if score > best_score {
                best_score = score;
                best_move = mv;
            }

            alpha = max(score, alpha);

            if alpha >= beta {
                break;
            }
        }

        let flag =  if best_score <= alpha_original {
            Bound::Upper
        } else if best_score >= beta {
            Bound::Lower
        } else {
            Bound::Exact
        };

        self.transposition_table.store(board.hash, depth, best_score, flag, best_move, ply);

        best_score
    }

    fn quiescence(&mut self, board: &mut Board, ply: i32, mut alpha: i32, beta: i32) -> i32 {
        let in_check = is_attacked(
            &self.ctx,
            board,
            board.pieces[board.side_to_move][KING]
                .trailing_zeros() as usize,
            board.side_to_move ^ 1,
            board.occupied,
        );

        if !in_check {
            let stand_pat = Evaluation::evaluate(board);

            if stand_pat >= beta {
                return stand_pat;
            }

            if stand_pat > alpha {
                alpha = stand_pat;
            }
        }

        let mut moves = MoveList::default();

        if in_check {
            generate_legal_moves(
                &self.ctx,
                board,
                &mut moves,
            );
        } else {
            generate_captures(
                &self.ctx,
                board,
                &mut moves,
            );
        }

        if moves.len == 0 {
            if in_check {
                return -MATE + ply;
            }

            return alpha;
        }

        for mv in moves.moves[..moves.len].iter().copied() {
            let state = board.make_move(mv);

            let score = -self.quiescence(
                board,
                ply + 1,
                -beta,
                -alpha,
            );

            board.unmake_move(mv, state);

            if score >= beta {
                return score;
            }

            if score > alpha {
                alpha = score;
            }
        }

        alpha
    }
}