use std::{fmt, println};

pub struct Board {
    pub pieces: [[u64; 6]; 2],
    pub occupied: u64,
    pub by_color: [u64; 2],
    pub mailbox: [u8; 64], // 0xFF = empty, else (color << 3) | piece
    pub side_to_move: Color,
    pub castling: CastlingRights,
    pub en_passant: Option<u8>,
    pub halfmove_clock: u8,
    pub fullmove_number: u16,
    pub hash: u64,
}

pub type Color = usize;
pub const WHITE: Color = 0;
pub const BLACK: Color = 1;

pub type PieceType = usize;
pub const PAWN:   PieceType = 0;
pub const KNIGHT: PieceType = 1;
pub const BISHOP: PieceType = 2;
pub const ROOK:   PieceType = 3;
pub const QUEEN:  PieceType = 4;
pub const KING:   PieceType = 5;

pub const EMPTY: u8 = 0xFF;

#[inline(always)]
pub fn mailbox_encode(color: usize, piece: PieceType) -> u8 {
    ((color as u8) << 3) | (piece as u8)
}
#[inline(always)]
pub fn mailbox_color(val: u8) -> usize { (val >> 3) as usize }
#[inline(always)]
pub fn mailbox_piece(val: u8) -> PieceType { (val & 0x7) as PieceType }

// ── Castling ──────────────────────────────────────────────────────────────────

const CASTLING_ROOK_FROM: [[u64; 2]; 2] = [
    [1u64 << H1, 1u64 << A1], // White [kingside, queenside]
    [1u64 << H8, 1u64 << A8], // Black [kingside, queenside]
];
const CASTLING_ROOK_TO: [[u64; 2]; 2] = [
    [1u64 << F1, 1u64 << D1], // White [kingside, queenside]
    [1u64 << F8, 1u64 << D8], // Black [kingside, queenside]
];
const CASTLING_ROOK_FROM_SQ: [[usize; 2]; 2] = [
    [H1 as usize, A1 as usize],
    [H8 as usize, A8 as usize],
];
const CASTLING_ROOK_TO_SQ: [[usize; 2]; 2] = [
    [F1 as usize, D1 as usize],
    [F8 as usize, D8 as usize],
];

#[derive(Clone, Copy)]
pub struct CastlingRights(pub u8);

impl CastlingRights {
    pub const WHITE_KINGSIDE:  u8 = 0b0001;
    pub const WHITE_QUEENSIDE: u8 = 0b0010;
    pub const BLACK_KINGSIDE:  u8 = 0b0100;
    pub const BLACK_QUEENSIDE: u8 = 0b1000;
    pub const ALL:  Self = Self(0b1111);
    pub const NONE: Self = Self(0b0000);

    pub fn remove(&mut self, color: usize) {
        let mask: u8 = if color == 0 {
            Self::WHITE_KINGSIDE | Self::WHITE_QUEENSIDE
        } else {
            Self::BLACK_KINGSIDE | Self::BLACK_QUEENSIDE
        };
        self.0 &= !mask;
    }

    pub fn remove_rook(&mut self, color: usize, sq: usize) {
        if sq == CASTLING_ROOK_FROM_SQ[color][0] {
            // kingside rook
            self.0 &= !(1 << (color * 2));
        } else if sq == CASTLING_ROOK_FROM_SQ[color][1] {
            // queenside rook
            self.0 &= !(1 << (color * 2 + 1));
        }
    }

    #[inline(always)]
    pub fn kingside(&self, color: usize)  -> bool { self.0 & (1 << (color * 2))     != 0 }
    #[inline(always)]
    pub fn queenside(&self, color: usize) -> bool { self.0 & (1 << (color * 2 + 1)) != 0 }
}

// ── Square constants ──────────────────────────────────────────────────────────

pub type Square = u8;
pub const A1: Square = 0;  pub const B1: Square = 1;  pub const C1: Square = 2;
pub const D1: Square = 3;  pub const E1: Square = 4;  pub const F1: Square = 5;
pub const G1: Square = 6;  pub const H1: Square = 7;  pub const A2: Square = 8;
pub const B2: Square = 9;  pub const C2: Square = 10; pub const D2: Square = 11;
pub const E2: Square = 12; pub const F2: Square = 13; pub const G2: Square = 14;
pub const H2: Square = 15; pub const A3: Square = 16; pub const B3: Square = 17;
pub const C3: Square = 18; pub const D3: Square = 19; pub const E3: Square = 20;
pub const F3: Square = 21; pub const G3: Square = 22; pub const H3: Square = 23;
pub const A4: Square = 24; pub const B4: Square = 25; pub const C4: Square = 26;
pub const D4: Square = 27; pub const E4: Square = 28; pub const F4: Square = 29;
pub const G4: Square = 30; pub const H4: Square = 31; pub const A5: Square = 32;
pub const B5: Square = 33; pub const C5: Square = 34; pub const D5: Square = 35;
pub const E5: Square = 36; pub const F5: Square = 37; pub const G5: Square = 38;
pub const H5: Square = 39; pub const A6: Square = 40; pub const B6: Square = 41;
pub const C6: Square = 42; pub const D6: Square = 43; pub const E6: Square = 44;
pub const F6: Square = 45; pub const G6: Square = 46; pub const H6: Square = 47;
pub const A7: Square = 48; pub const B7: Square = 49; pub const C7: Square = 50;
pub const D7: Square = 51; pub const E7: Square = 52; pub const F7: Square = 53;
pub const G7: Square = 54; pub const H7: Square = 55; pub const A8: Square = 56;
pub const B8: Square = 57; pub const C8: Square = 58; pub const D8: Square = 59;
pub const E8: Square = 60; pub const F8: Square = 61; pub const G8: Square = 62;
pub const H8: Square = 63;

pub const SQUARE_BB: [u64; 64] = {
    let mut t = [0u64; 64];
    let mut i = 0;
    while i < 64 { t[i] = 1u64 << i; i += 1; }
    t
};

#[inline(always)]
pub const fn bb(sq: Square) -> u64 { SQUARE_BB[sq as usize] }

// ── Board ─────────────────────────────────────────────────────────────────────

impl Board {
    pub fn startpos() -> Self {
        let pieces = [
            [
                0x000000000000FF00, // white pawns
                0x0000000000000042, // white knights
                0x0000000000000024, // white bishops
                0x0000000000000081, // white rooks
                0x0000000000000008, // white queen
                0x0000000000000010, // white king
            ],
            [
                0x00FF000000000000, // black pawns
                0x4200000000000000, // black knights
                0x2400000000000000, // black bishops
                0x8100000000000000, // black rooks
                0x0800000000000000, // black queen
                0x1000000000000000, // black king
            ],
        ];
        let by_color = [0x000000000000FFFFu64, 0xFFFF000000000000u64];
        let occupied = by_color[0] | by_color[1];
        let mailbox = Self::build_mailbox(&pieces);

        Self {
            pieces,
            occupied,
            by_color,
            mailbox,
            side_to_move: WHITE,
            castling: CastlingRights::ALL,
            en_passant: None,
            halfmove_clock: 0,
            fullmove_number: 1, // FEN standard: starts at 1
            hash: 0,            // TODO: compute Zobrist hash
        }
    }

    pub fn from_fen(fen: &str) -> Self {
        let mut pieces = [[0u64; 6]; 2];
        let mut by_color = [0u64; 2];

        let mut parts = fen.split_whitespace();
        let board    = parts.next().expect("missing board");
        let side     = parts.next().expect("missing side to move");
        let castling = parts.next().expect("missing castling rights");
        let ep       = parts.next().expect("missing en passant");
        let halfmove = parts.next().unwrap_or("0");
        let fullmove = parts.next().unwrap_or("1");

        // Parse piece placement (rank 8 down to rank 1 in FEN)
        let mut sq: usize = 56; // start at a8
        for c in board.chars() {
            match c {
                '/' => {
                    // move down one rank; sq is already past the h-file,
                    // so go back two ranks worth
                    sq = sq.saturating_sub(16);
                }
                '1'..='8' => {
                    sq += c as usize - '0' as usize;
                }
                _ => {
                    let color = if c.is_ascii_uppercase() { 0usize } else { 1 };
                    let piece = match c.to_ascii_lowercase() {
                        'p' => PAWN, 'n' => KNIGHT, 'b' => BISHOP,
                        'r' => ROOK, 'q' => QUEEN,  'k' => KING,
                        _ => panic!("invalid piece char '{c}'"),
                    };
                    let bit = 1u64 << sq;
                    pieces[color][piece] |= bit;
                    by_color[color]      |= bit;
                    sq += 1;
                }
            }
        }

        let occupied = by_color[0] | by_color[1];

        let side_to_move = match side {
            "w" => WHITE,
            "b" => BLACK,
            _   => panic!("invalid side to move '{side}'"),
        };

        let mut rights = 0u8;
        for c in castling.chars() {
            match c {
                'K' => rights |= CastlingRights::WHITE_KINGSIDE,
                'Q' => rights |= CastlingRights::WHITE_QUEENSIDE,
                'k' => rights |= CastlingRights::BLACK_KINGSIDE,
                'q' => rights |= CastlingRights::BLACK_QUEENSIDE,
                '-' => {}
                _   => panic!("invalid castling char '{c}'"),
            }
        }

        let en_passant = if ep == "-" {
            None
        } else {
            let b = ep.as_bytes();
            let file = (b[0] - b'a') as usize;
            let rank = (b[1] - b'1') as usize;
            Some((rank * 8 + file) as u8)
        };

        let mailbox = Self::build_mailbox(&pieces);

        Self {
            pieces,
            occupied,
            by_color,
            mailbox,
            side_to_move,
            castling: CastlingRights(rights),
            en_passant,
            halfmove_clock: halfmove.parse().unwrap_or(0),
            fullmove_number: fullmove.parse().unwrap_or(1),
            hash: 0, // TODO: compute Zobrist hash
        }
    }

    // Build the mailbox from the bitboards (used at construction time only)
    fn build_mailbox(pieces: &[[u64; 6]; 2]) -> [u8; 64] {
        let mut mb = [EMPTY; 64];
        for color in 0..2 {
            for piece in 0..6 {
                let mut bb = pieces[color][piece];
                while bb != 0 {
                    let sq = bb.trailing_zeros() as usize;
                    mb[sq] = mailbox_encode(color, piece);
                    bb &= bb - 1;
                }
            }
        }
        mb
    }

    pub fn make_move_uci(&mut self, mv: &str) {
        debug_assert!(mv.len() >= 4);
        let bytes = mv.as_bytes();

        let from = ((bytes[1] - b'1') * 8 + (bytes[0] - b'a')) as usize;
        let to   = ((bytes[3] - b'1') * 8 + (bytes[2] - b'a')) as usize;
        let promotion: Option<PieceType> = if bytes.len() >= 5 {
            Some(match bytes[4] {
                b'q' => QUEEN, b'r' => ROOK,
                b'b' => BISHOP, b'n' => KNIGHT,
                _ => QUEEN,
            })
        } else {
            None
        };

        let us   = self.side_to_move;
        let them = us ^ 1;

        let from_bb = 1u64 << from;
        let to_bb   = 1u64 << to;

        // O(1) piece lookup via mailbox
        let mb_val = self.mailbox[from];
        debug_assert!(mb_val != EMPTY, "no piece on source square");
        let piece = mailbox_piece(mb_val) as usize;

        let is_capture    = self.by_color[them] & to_bb != 0;
        let is_en_passant = piece == PAWN
            && !is_capture
            && self.en_passant.map_or(false, |ep| to == ep as usize);

        // ── Remove captured piece ─────────────────────────────────────────
        if is_capture {
            let cap = mailbox_piece(self.mailbox[to]) as usize;
            self.pieces[them][cap] &= !to_bb;
            self.by_color[them]    &= !to_bb;
            self.mailbox[to]        = EMPTY;
            self.castling.remove_rook(them, to); // rook captured on start sq?
        }

        // ── En passant: remove the captured pawn ─────────────────────────
        if is_en_passant {
            let cap_sq = if us == 0 { to - 8 } else { to + 8 };
            let cap_bb = 1u64 << cap_sq;
            self.pieces[them][PAWN] &= !cap_bb;
            self.by_color[them]     &= !cap_bb;
            self.occupied           &= !cap_bb;
            self.mailbox[cap_sq]     = EMPTY;
        }

        // ── Move the piece ────────────────────────────────────────────────
        let landed_piece = promotion.unwrap_or(piece);

        self.pieces[us][piece]        &= !from_bb;
        self.pieces[us][landed_piece] |=  to_bb;
        self.by_color[us]             ^=  from_bb | to_bb;
        self.occupied                  = (self.occupied & !(from_bb | to_bb))
                                         | to_bb
                                         | (self.occupied & from_bb ^ from_bb); // clears from
        // simpler occupied update:
        self.occupied &= !from_bb;
        self.occupied |=  to_bb;

        self.mailbox[from] = EMPTY;
        self.mailbox[to]   = mailbox_encode(us, landed_piece);

        // ── Castling: move the rook ───────────────────────────────────────
        if piece == KING {
            let diff = to as i32 - from as i32;
            let side = if diff == 2 { 0 } else if diff == -2 { 1 } else { usize::MAX };
            if side < 2 {
                let rf    = CASTLING_ROOK_FROM[us][side];
                let rt    = CASTLING_ROOK_TO[us][side];
                let rf_sq = CASTLING_ROOK_FROM_SQ[us][side];
                let rt_sq = CASTLING_ROOK_TO_SQ[us][side];
                self.pieces[us][ROOK] = (self.pieces[us][ROOK] & !rf) | rt;
                self.by_color[us]     = (self.by_color[us]     & !rf) | rt;
                self.occupied         = (self.occupied          & !rf) | rt;
                self.mailbox[rf_sq]   = EMPTY;
                self.mailbox[rt_sq]   = mailbox_encode(us, ROOK);
            }
            self.castling.remove(us);
        }

        if piece == ROOK {
            self.castling.remove_rook(us, from);
        }

        // ── En passant square for next move ──────────────────────────────
        self.en_passant = if piece == PAWN && (to as i32 - from as i32).abs() == 16 {
            Some(((from + to) / 2) as u8)
        } else {
            None
        };

        // ── Halfmove clock ────────────────────────────────────────────────
        if piece == PAWN || is_capture || is_en_passant {
            self.halfmove_clock = 0;
        } else {
            self.halfmove_clock += 1;
        }

        // ── Flip side, increment fullmove ─────────────────────────────────
        self.side_to_move = if us == 0 { BLACK } else { WHITE };
        if us == 1 {
            // Black just moved → increment before White's next move
            self.fullmove_number += 1;
        }

        println!("{self}");
    }
}

// ── Display ───────────────────────────────────────────────────────────────────

impl fmt::Display for Board {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        const PIECE_CHARS: [[char; 6]; 2] = [
            ['P', 'N', 'B', 'R', 'Q', 'K'],
            ['p', 'n', 'b', 'r', 'q', 'k'],
        ];
        for rank in (0..8).rev() {
            write!(f, "{} ", rank + 1)?;
            for file in 0..8 {
                let sq = rank * 8 + file;
                let ch = if self.mailbox[sq] == EMPTY {
                    '_'
                } else {
                    let c = mailbox_color(self.mailbox[sq]);
                    let p = mailbox_piece(self.mailbox[sq]) as usize;
                    PIECE_CHARS[c][p]
                };
                write!(f, "{ch} ")?;
            }
            writeln!(f)?;
        }
        writeln!(f, "_  a b c d e f g h")?;
        writeln!(f, "Side: {:?}  EP: {:?}  Castling: {:04b}",
            self.side_to_move, self.en_passant, self.castling.0)?;
        Ok(())
    }
}