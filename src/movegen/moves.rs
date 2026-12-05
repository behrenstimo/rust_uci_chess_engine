use crate::constants::*;

pub struct MoveList {
    pub moves: [Move; MAX_MOVES],
    pub len: usize,
}

impl MoveList {
    pub fn default() -> Self {
        Self { moves: [Move(0); MAX_MOVES], len: 0 }
    }

    #[inline(always)]
    pub fn push(&mut self, mv: Move) {
        self.moves[self.len] = mv;
        self.len += 1;
    }
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct Move(pub u32);

impl Move {
    pub const NULL: Move = Move(0);

    #[inline(always)]
    pub const fn new(from: u8, to: u8, flags: Flag, captured: u8,) -> Self {
        Move(
            (from     as u32)        |
            ((to      as u32) << 6)  |
            ((flags   as u32) << 12) |
            ((captured as u32) << 20)
        )
    }

    #[inline(always)]
    pub const fn from(self) -> usize {
        (self.0 & 0x3F) as usize
    }

    #[inline(always)]
    pub const fn to(self) -> usize {
        ((self.0 >> 6) & 0x3F) as usize
    }

    #[inline(always)]
    pub const fn flags(self) -> Flag {
        ((self.0 >> 12) & 0xFF) as Flag
    }

    #[inline(always)]
    pub fn captured(self) -> PieceType {
        ((self.0 >> 20) & 0b111) as PieceType
    }

    #[inline(always)]
    pub fn promoted(self) -> PieceType {
        // PROMOTE_QUEEN(4) -> QUEEN(4), PROMOTE_ROOK(5) -> ROOK(3),
        // PROMOTE_BISHOP(6) -> BISHOP(2), PROMOTE_KNIGHT(7) -> KNIGHT(1)
        debug_assert!(self.is_promotion());
        8 - (self.flags() & PROMOTION_MASK) as PieceType
    }

    #[inline(always)]
    pub fn is_null(self) -> bool {
        self.0 == 0
    }

    #[inline(always)]
    pub fn is_capture(self) -> bool {
        self.flags() & CAPTURE != 0
    }

    #[inline(always)]
    pub fn is_promotion(self) -> bool {
        self.flags() & 0b100 != 0
    }

    #[inline(always)]
    pub fn is_en_passant(self) -> bool {
        self.flags() == EN_PASSANT | CAPTURE
    }

    #[inline(always)]
    pub fn is_castling(self) -> bool {
        self.flags() == CASTLING
    }

    #[inline(always)]
    pub fn is_double_push(self) -> bool {
        self.flags() == QUIET | DOUBLE_PUSH
    }

    pub fn to_uci(self) -> String {
        let from: u8 = self.from() as u8;
        let to: u8 = self.to() as u8;

        let mut result: String = String::with_capacity(5);

        result.push((b'a' + from % 8) as char);
        result.push((b'1' + from / 8) as char);
        result.push((b'a' + to % 8) as char);
        result.push((b'1' + to / 8) as char);

        match self.flags() & PROMOTION_MASK {
            PROMOTE_KNIGHT => result.push('n'),
            PROMOTE_BISHOP => result.push('b'),
            PROMOTE_ROOK   => result.push('r'),
            PROMOTE_QUEEN  => result.push('q'),
            _ => {}
        }

        result
    }
}