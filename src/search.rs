use rand::Rng;

use crate::{board::Board, context::Ctx, movegen::{generate_legal_moves, moves::{Move, MoveList}}, uci::GoParams};

pub struct Search {

}

impl Search {
    pub fn find_best_move(board: &Board, params: &GoParams, ctx: &Ctx) -> String {
        let mut moves = MoveList { moves: [Move(0); 256], len: 0 };
        generate_legal_moves(ctx, board, &mut moves);
        let mut rng = rand::rng();
        let size = moves.len;
        let n = rng.random_range(0..size);
        return moves.moves[n].to_uci();
    }
}