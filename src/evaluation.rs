mod eval_score;
mod eval_constants;

pub use eval_score::EvalScore;

use crate::{board::Board, constants::*, evaluation::eval_constants::*};

/// Material + piece-square value of a piece on a square, from White's view (negative
/// for Black). The board keeps the sum over all pieces up to date in make_move.
pub static PSQT: [[[EvalScore; 64]; 6]; 2] = build_psqt();

const fn build_psqt() -> [[[EvalScore; 64]; 6]; 2] {
    let mut table = [[[EvalScore::ZERO; 64]; 6]; 2];
    let mut piece = 0;
    while piece < 6 {
        let mut sq = 0;
        while sq < 64 {
            // The tables are laid out from White's view with a8 first (index 0),
            // squares are numbered from a1 = 0, so White's squares are flipped.
            table[WHITE][piece][sq] = EvalScore {
                mg: MG_PIECE_VALUE[piece] + MG_PST[piece][sq ^ 56],
                eg: EG_PIECE_VALUE[piece] + EG_PST[piece][sq ^ 56],
            };
            table[BLACK][piece][sq] = EvalScore {
                mg: -(MG_PIECE_VALUE[piece] + MG_PST[piece][sq]),
                eg: -(EG_PIECE_VALUE[piece] + EG_PST[piece][sq]),
            };
            sq += 1;
        }
        piece += 1;
    }
    table
}

pub struct Evaluation {

}

impl Evaluation {
    pub fn evaluate(board: &Board) -> i32 {
        let score = board.psqt;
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

    /// Material and piece-square sum of all pieces, computed from scratch
    /// (when a board is set up; make_move updates it incrementally).
    pub fn psqt(pieces: &[[u64; 6]; 2]) -> EvalScore {
        let mut score = EvalScore::ZERO;
        for color in 0..2 {
            for piece in 0..6 {
                let mut bb = pieces[color][piece];
                while bb != 0 {
                    let sq = bb.trailing_zeros() as usize;
                    bb &= bb - 1;
                    score += PSQT[color][piece][sq];
                }
            }
        }
        score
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
