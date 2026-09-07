use crate::board::zobrist::{Zobrist, generate_zobrist};

pub const EMPTY: u8 = 0xFF;

pub type Color = usize;
pub const WHITE: Color = 0;
pub const BLACK: Color = 1;

pub type PieceType = usize;
pub const PAWN:     PieceType = 0;
pub const KNIGHT:   PieceType = 1;
pub const BISHOP:   PieceType = 2;
pub const ROOK:     PieceType = 3;
pub const QUEEN:    PieceType = 4;
pub const KING:     PieceType = 5;

pub const PIECE_MASK: u8 = 0b0111;

pub const WHITE_KINGSIDE:  u8 = 0b0001;
pub const WHITE_QUEENSIDE: u8 = 0b0010;
pub const BLACK_KINGSIDE:  u8 = 0b0100;
pub const BLACK_QUEENSIDE: u8 = 0b1000;
pub const ALL:             u8 = 0b1111;
pub const NONE:            u8 = 0b0000;

pub const RANK_1: u64 = 0x0000_0000_0000_00FF;
pub const RANK_2: u64 = 0x0000_0000_0000_FF00;
pub const RANK_3: u64 = 0x0000_0000_00FF_0000;
pub const RANK_4: u64 = 0x0000_0000_FF00_0000;
pub const RANK_5: u64 = 0x0000_00FF_0000_0000;
pub const RANK_6: u64 = 0x0000_FF00_0000_0000;
pub const RANK_7: u64 = 0x00FF_0000_0000_0000;
pub const RANK_8: u64 = 0xFF00_0000_0000_0000;

pub const RANKS: [u64; 64] = {
    let all_ranks: [u64; 8] = [RANK_1, RANK_2, RANK_3, RANK_4, RANK_5, RANK_6, RANK_7, RANK_8];
    let mut ranks: [u64; 64] = [0; 64];
    let mut i = 0;
    while i < 8 {
        ranks[i + 0] = all_ranks[0];
        ranks[i + 8] = all_ranks[1];
        ranks[i + 16] = all_ranks[2];
        ranks[i + 24] = all_ranks[3];
        ranks[i + 32] = all_ranks[4];
        ranks[i + 40] = all_ranks[5];
        ranks[i + 48] = all_ranks[6];
        ranks[i + 56] = all_ranks[7];
        i += 1;
    }
    ranks
};

pub const FILE_A: u64 = 0x0101_0101_0101_0101;
pub const FILE_H: u64 = 0x8080_8080_8080_8080;

pub const PAWN_ATTACKS_LEFT:  u64 = !FILE_H;
pub const PAWN_ATTACKS_RIGHT: u64 = !FILE_A;

pub type Flag = u8;
pub const PROMOTION_MASK: Flag = 0b0000_0111;
pub const PROMOTE_QUEEN:  Flag = 0b0000_0100;
pub const PROMOTE_ROOK:   Flag = 0b0000_0101;
pub const PROMOTE_BISHOP: Flag = 0b0000_0110;
pub const PROMOTE_KNIGHT: Flag = 0b0000_0111;
pub const QUIET:          Flag = 0b0000_1000;
pub const CAPTURE:        Flag = 0b0001_0000;
pub const DOUBLE_PUSH:    Flag = 0b0010_0000;
pub const EN_PASSANT:     Flag = 0b0100_0000;
pub const CASTLING:       Flag = 0b1000_0000;

pub const INF: i32 = 30_000;
pub const MATE: i32 = 29_000;
pub const NO_SCORE: i32 = i32::MIN;
pub const MAX_DEPTH: i32 = 4;
pub const MAX_PLY: i32 = 256;
pub const MAX_MOVES: usize = 256;

pub const ZOBRIST: Zobrist = generate_zobrist();

pub const PROMOTION_BONUS: i32 = 20_000;
pub const CAPTURE_VALUE_MULTIPLIER: i32 = 16;
pub const HISTORY_MAX: i32 = 16_384;

pub const PIECE_VALUE: [i32; 6] = [
    100,   // pawn
    320,   // knight
    330,   // bishop
    500,   // rook
    900,   // queen
    20_000 // king
];