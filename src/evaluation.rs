mod eval_score;
mod eval_constants;

use crate::{board::Board, constants::*, evaluation::{eval_constants::*, eval_score::EvalScore}};

pub struct Evaluation {

}

impl Evaluation {
    pub fn evaluate(board: &Board) -> i32 {
        let mut score = EvalScore::ZERO;

        Self::evaluate_material(board, &mut score);
        Self::evaluate_pst(board, &mut score);

        let phase = Self::game_phase(board);

        let eval =
            (score.mg * phase +
             score.eg * (MAX_PHASE - phase))
            / MAX_PHASE;

        if board.side_to_move == WHITE {
            eval
        } else {
            -eval
        }
    }

    #[inline(always)]
    fn evaluate_material(board: &Board, score: &mut EvalScore) {
        for piece in 0..6 {
            let white = board.pieces[WHITE as usize][piece].count_ones() as i32;
            let black = board.pieces[BLACK as usize][piece].count_ones() as i32;

            let count = white - black;

            score.mg += count * MG_PIECE_VALUE[piece];
            score.eg += count * EG_PIECE_VALUE[piece];
        }
    }

    #[inline(always)]
    fn evaluate_pst(board: &Board, score: &mut EvalScore) {
        for piece in 0..6 {
            let mut white = board.pieces[WHITE as usize][piece];

            while white != 0 {
                let sq = white.trailing_zeros() as usize;
                white &= white - 1;

                // The tables are laid out from White's view with a8 first (index 0),
                // squares are numbered from a1 = 0, so White's squares are flipped.
                score.mg += MG_PST[piece][sq ^ 56];
                score.eg += EG_PST[piece][sq ^ 56];
            }

            let mut black = board.pieces[BLACK as usize][piece];

            while black != 0 {
                let sq = black.trailing_zeros() as usize;
                black &= black - 1;

                score.mg -= MG_PST[piece][sq];
                score.eg -= EG_PST[piece][sq];
            }
        }
    }

    fn game_phase(board: &Board) -> i32 {
        let mut phase: i32 = 0;
        
        for color in 0..2 {
            phase += board.pieces[color][KNIGHT].count_ones() as i32;
            phase += board.pieces[color][BISHOP].count_ones() as i32;
            phase += 2 * board.pieces[color][ROOK].count_ones() as i32;
            phase += 4 * board.pieces[color][QUEEN].count_ones() as i32; 
        }

        phase.min(24)
    }
}