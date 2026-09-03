mod evaluation_result;

use crate::{board::Board, constants::{INF, KING, MATE}, context::Ctx, engine::SearchResult, evaluate::Evaluate, movegen::{generate_legal_moves, is_attacked, moves::{Move, MoveList}}, uci::GoParams};

const MAX_DEPTH: i32 = 6;

pub struct Search {

}

impl Search {

    pub fn find_best_move(board: &mut Board, params: &GoParams, ctx: &Ctx) -> SearchResult {
        let mut moves = MoveList { moves: [Move(0); 256], len: 0 };
        generate_legal_moves(ctx, board, &mut moves);
        let mut result = Self::search_root(board, 1, ctx);

        for depth in 2..=MAX_DEPTH {
            result = Self::search_root(board, depth, ctx);
        }
        let score = result.score;
        println!("Score: {score}");
        result
    }

    fn search_root(board: &mut Board, depth: i32, ctx: &Ctx) -> SearchResult {
        let mut best_move = Move::NULL;
        let mut alpha = -INF;
        let beta = INF;
        let mut moves = MoveList { moves: [Move(0); 256], len: 0 };
        generate_legal_moves(ctx, board, &mut moves);

        for index in 0..moves.len {
            let mv = moves.moves[index];
            let state = board.make_move(mv);

            let score = -Self::search(board, depth - 1, -beta, -alpha, ctx);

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

    fn search(board: &mut Board, depth: i32, mut alpha: i32, beta: i32, ctx: &Ctx) -> i32 {
        if depth == 0 {
            return Evaluate::evaluate(board);
        }
        
        let mut moves = MoveList { moves: [Move(0); 256], len: 0 };
        generate_legal_moves(ctx, board, &mut moves);

        if moves.len == 0 {
            if is_attacked(ctx, board, board.pieces[board.side_to_move][KING].trailing_zeros() as usize, board.side_to_move ^ 1, board.occupied) {
                return - (MATE + depth);
            } else {
                return 0;
            }
        }

        let mut best = -INF;

        for index in 0..moves.len {
            let mv = moves.moves[index];
            let state = board.make_move(mv);

            let score = -Self::search(board, depth - 1, -beta, -alpha, ctx);

            board.unmake_move(mv, state);

            best = best.max(score);
            alpha = alpha.max(score);

            if alpha >= beta {
                break;
            }
        }

        best
    }
}