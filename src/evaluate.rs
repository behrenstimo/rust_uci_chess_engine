use crate::{board::Board};

type Score = i32;

const PAWN_SCORE: Score = 100;
const KNIGHT_SCORE: Score = 320;
const BISHOP_SCORE: Score = 330;
const ROOK_SCORE: Score = 500;
const QUEEN_SCORE: Score = 900;
const PIECE_VALUE: [Score; 5] = [PAWN_SCORE, KNIGHT_SCORE, BISHOP_SCORE, ROOK_SCORE, QUEEN_SCORE];

pub struct Evaluate {

}


impl Evaluate {
    pub fn evaluate(board: &Board) -> Score {
        Evaluate::evaluate_material(board)
    }

    fn evaluate_material(board: &Board) -> Score {
        let mut score = 0;

        for piece in 0..5 {
            let us = board.pieces[board.side_to_move][piece].count_ones() as i32;
            let them = board.pieces[board.side_to_move ^ 1][piece].count_ones() as i32;

            score += (us - them) * PIECE_VALUE[piece];
        }

        score
    }
}