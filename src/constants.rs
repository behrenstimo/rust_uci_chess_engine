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
pub const RANK_3: u64 = 0x0000_0000_00FF_0000;
pub const RANK_6: u64 = 0x0000_FF00_0000_0000;
pub const RANK_8: u64 = 0xFF00_0000_0000_0000;
pub const FILE_A: u64 = 0x0101_0101_0101_0101;
pub const FILE_H: u64 = 0x8080_8080_8080_8080;

pub const PAWN_ATTACKS_LEFT:  u64 = !FILE_A;
pub const PAWN_ATTACKS_RIGHT: u64 = !FILE_H;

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