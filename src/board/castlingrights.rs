use crate::{board::CASTLING_ROOK_FROM_SQ, constants::*};

#[derive(Clone, Copy, PartialEq, Debug, Eq)]
pub struct CastlingRights(pub u8);

impl CastlingRights {
    pub const ALL:  Self = Self(0b1111);
    pub const NONE: Self = Self(0b0000);

    pub fn remove(&mut self, color: usize) {
        let mask: u8 = if color == 0 {
            WHITE_KINGSIDE | WHITE_QUEENSIDE
        } else {
            BLACK_KINGSIDE | BLACK_QUEENSIDE
        };
        self.0 &= !mask;
    }

    pub fn remove_rook(&mut self, color: usize, sq: usize) {
        if sq == CASTLING_ROOK_FROM_SQ[color][0] {
            self.0 &= !(1 << (color * 2));
        } else if sq == CASTLING_ROOK_FROM_SQ[color][1] {
            self.0 &= !(1 << (color * 2 + 1));
        }
    }

    #[inline(always)]
    pub fn kingside(&self, color: usize) -> bool {
        self.0 & (1 << (color * 2)) != 0
    }

    #[inline(always)]
    pub fn queenside(&self, color: usize) -> bool {
        self.0 & (1 << (color * 2 + 1)) != 0
    }

    #[inline(always)]
    pub fn bits(&self) -> usize {
        self.0 as usize
    }
}