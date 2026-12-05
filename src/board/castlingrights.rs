use crate::constants::*;

#[derive(Clone, Copy, PartialEq, Debug, Eq)]
pub struct CastlingRights(pub u8);

/// Rights that survive a move touching a square (as origin or destination).
/// Moving the king or a rook off its home square, or capturing a rook on its
/// home square, clears the matching rights. All other squares keep everything.
const UPDATE_MASK: [u8; 64] = {
    let mut t = [ALL; 64];
    t[0]  = ALL & !WHITE_QUEENSIDE;                    // a1
    t[4]  = ALL & !(WHITE_KINGSIDE | WHITE_QUEENSIDE); // e1
    t[7]  = ALL & !WHITE_KINGSIDE;                     // h1
    t[56] = ALL & !BLACK_QUEENSIDE;                    // a8
    t[60] = ALL & !(BLACK_KINGSIDE | BLACK_QUEENSIDE); // e8
    t[63] = ALL & !BLACK_KINGSIDE;                     // h8
    t
};

impl CastlingRights {
    pub const ALL:  Self = Self(0b1111);
    pub const NONE: Self = Self(0b0000);

    /// Updates the rights for a move from `from` to `to`.
    #[inline(always)]
    pub fn update(&mut self, from: usize, to: usize) {
        self.0 &= UPDATE_MASK[from] & UPDATE_MASK[to];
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
