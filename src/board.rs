pub struct Board {
    pub pieces: [[u64; 6]; 2],
    pub occupied: u64,
    pub by_color: [u64; 2],
    pub side_to_move: Color,
    pub castling: CastlingRights,
    pub en_passant: Option<u8>,
    pub halfmove_clock: u8,
    pub fullmove_number: u16,
    pub hash: u64,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Color { White = 0, Black = 1 }

pub type PieceType = usize;
pub const PAWN: PieceType = 0;
pub const KNIGHT: PieceType = 1;
pub const BISHOP: PieceType = 2;
pub const ROOK: PieceType = 3;
pub const QUEEN: PieceType = 4;
pub const KING: PieceType = 5;

pub struct CastlingRights(pub u8);

impl CastlingRights {
    pub const WHITE_KINGSIDE: u8  = 1 << 0;
    pub const WHITE_QUEENSIDE: u8 = 1 << 1;
    pub const BLACK_KINGSIDE: u8  = 1 << 2;
    pub const BLACK_QUEENSIDE: u8 = 1 << 3;

    pub const NONE: Self = Self(0);

    pub const ALL: Self = Self(
        Self::WHITE_KINGSIDE
        | Self::WHITE_QUEENSIDE
        | Self::BLACK_KINGSIDE
        | Self::BLACK_QUEENSIDE,
    );

    #[inline(always)]
    pub fn white_kingside(self) -> bool {
        self.0 & Self::WHITE_KINGSIDE != 0
    }

    #[inline(always)]
    pub fn white_queenside(self) -> bool {
        self.0 & Self::WHITE_QUEENSIDE != 0
    }

    #[inline(always)]
    pub fn black_kingside(self) -> bool {
        self.0 & Self::BLACK_KINGSIDE != 0
    }

    #[inline(always)]
    pub fn black_queenside(self) -> bool {
        self.0 & Self::BLACK_QUEENSIDE != 0
    }
}

pub type Square = u8;

pub const A1: Square = 0;
pub const B1: Square = 1;
pub const C1: Square = 2;
pub const D1: Square = 3;
pub const E1: Square = 4;
pub const F1: Square = 5;
pub const G1: Square = 6;
pub const H1: Square = 7;
pub const A2: Square = 8;
pub const B2: Square = 9;
pub const C2: Square = 10;
pub const D2: Square = 11;
pub const E2: Square = 12;
pub const F2: Square = 13;
pub const G2: Square = 14;
pub const H2: Square = 15;
pub const A3: Square = 16;
pub const B3: Square = 17;
pub const C3: Square = 18;
pub const D3: Square = 19;
pub const E3: Square = 20;
pub const F3: Square = 21;
pub const G3: Square = 22;
pub const H3: Square = 23;
pub const A4: Square = 24;
pub const B4: Square = 25;
pub const C4: Square = 26;
pub const D4: Square = 27;
pub const E4: Square = 28;
pub const F4: Square = 29;
pub const G4: Square = 30;
pub const H4: Square = 31;
pub const A5: Square = 32;
pub const B5: Square = 33;
pub const C5: Square = 34;
pub const D5: Square = 35;
pub const E5: Square = 36;
pub const F5: Square = 37;
pub const G5: Square = 38;
pub const H5: Square = 39;
pub const A6: Square = 40;
pub const B6: Square = 41;
pub const C6: Square = 42;
pub const D6: Square = 43;
pub const E6: Square = 44;
pub const F6: Square = 45;
pub const G6: Square = 46;
pub const H6: Square = 47;
pub const A7: Square = 48;
pub const B7: Square = 49;
pub const C7: Square = 50;
pub const D7: Square = 51;
pub const E7: Square = 52;
pub const F7: Square = 53;
pub const G7: Square = 54;
pub const H7: Square = 55;
pub const A8: Square = 56;
pub const B8: Square = 57;
pub const C8: Square = 58;
pub const D8: Square = 59;
pub const E8: Square = 60;
pub const F8: Square = 61;
pub const G8: Square = 62;
pub const H8: Square = 63;

pub const SQUARE_BB: [u64; 64] = [
    1 << 0,
    1 << 1,
    1 << 2,
    1 << 3,
    1 << 4,
    1 << 5,
    1 << 6,
    1 << 7,
    1 << 8,
    1 << 9,
    1 << 10,
    1 << 11,
    1 << 12,
    1 << 13,
    1 << 14,
    1 << 15,
    1 << 16,
    1 << 17,
    1 << 18,
    1 << 19,
    1 << 20,
    1 << 21,
    1 << 22,
    1 << 23,
    1 << 24,
    1 << 25,
    1 << 26,
    1 << 27,
    1 << 28,
    1 << 29,
    1 << 30,
    1 << 31,
    1 << 32,
    1 << 33,
    1 << 34,
    1 << 35,
    1 << 36,
    1 << 37,
    1 << 38,
    1 << 39,
    1 << 40,
    1 << 41,
    1 << 42,
    1 << 43,
    1 << 44,
    1 << 45,
    1 << 46,
    1 << 47,
    1 << 48,
    1 << 49,
    1 << 50,
    1 << 51,
    1 << 52,
    1 << 53,
    1 << 54,
    1 << 55,
    1 << 56,
    1 << 57,
    1 << 58,
    1 << 59,
    1 << 60,
    1 << 61,
    1 << 62,
    1 << 63,
];

#[inline(always)]
pub const fn bb(square: Square) -> u64 {
    SQUARE_BB[square as usize]
}

impl Board {
    pub fn startpos() -> Self {
        Self {
            pieces: [
                // White
                [
                    0x000000000000FF00, // pawns
                    0x0000000000000042, // knights
                    0x0000000000000024, // bishops
                    0x0000000000000081, // rooks
                    0x0000000000000008, // queen
                    0x0000000000000010, // king
                ],

                // Black
                [
                    0x00FF000000000000, // pawns 
                    0x4200000000000000, // knights
                    0x2400000000000000, // bishops
                    0x8100000000000000, // rooks
                    0x0800000000000000, // queen
                    0x1000000000000000, // king
                ], 
            ],
            occupied: 0xFFFF00000000FFFF,
            by_color: [
                0x000000000000FFFF, // white
                0xFFFF000000000000, // black
            ],
            side_to_move: Color::White,
            castling: CastlingRights::ALL,
            en_passant: None,
            halfmove_clock: 0,
            fullmove_number: 0,
            hash: 0
        }
    }

    pub fn from_fen(fen: &str) -> Self {
        let mut pieces = [[0u64; 6]; 2];
        let mut by_color = [0u64; 2];

        let mut parts = fen.split_whitespace();

        let board = parts.next().expect("Missing board");
        let side = parts.next().expect("Missing side to move");
        let castling = parts.next().expect("Missing castling rights");
        let ep = parts.next().expect("Missing en passant");
        let halfmove = parts.next().expect("Missing halfmove clock");
        let fullmove = parts.next().expect("Missing fullmove number");

        // Parse board
        let mut rank = 7;
        let mut file = 0;

        for c in board.chars() {
            match c {
                '/' => {
                    rank -= 1;
                    file = 0;
                }

                '1'..='8' => {
                    file += c.to_digit(10).unwrap() as usize;
                }

                _ => {
                    let color = if c.is_ascii_uppercase() { 0 } else { 1 };

                    let piece = match c.to_ascii_lowercase() {
                        'p' => 0,
                        'n' => 1,
                        'b' => 2,
                        'r' => 3,
                        'q' => 4,
                        'k' => 5,
                        _ => panic!("Invalid piece"),
                    };

                    let square = rank * 8 + file;
                    let bit = 1u64 << square;

                    pieces[color][piece] |= bit;
                    by_color[color] |= bit;

                    file += 1;
                }
            }
        }

        let occupied = by_color[0] | by_color[1];

        let side_to_move = match side {
            "w" => Color::White,
            "b" => Color::Black,
            _ => panic!("Invalid side to move"),
        };

        let mut rights = 0u8;

        if castling.contains('K') {
            rights |= CastlingRights::WHITE_KINGSIDE;
        }
        if castling.contains('Q') {
            rights |= CastlingRights::WHITE_QUEENSIDE;
        }
        if castling.contains('k') {
            rights |= CastlingRights::BLACK_KINGSIDE;
        }
        if castling.contains('q') {
            rights |= CastlingRights::BLACK_QUEENSIDE;
        }

        let castling = CastlingRights(rights);

        let en_passant = if ep == "-" {
            None
        } else {
            let bytes = ep.as_bytes();

            let file = (bytes[0] - b'a') as usize;
            let rank = (bytes[1] - b'1') as usize;

            Some((rank * 8 + file) as u8)
        };

        Self {
            pieces,
            occupied,
            by_color,
            side_to_move,
            castling,
            en_passant,
            halfmove_clock: halfmove.parse().unwrap(),
            fullmove_number: fullmove.parse().unwrap(),
            hash: 0,
        }
    }

    pub fn make_move_uci(&mut self, mv: &String) {
        if mv.len() < 4 {
            panic!("UCI move is invalid");
        }

        let bytes = mv.as_bytes();

        let from_file = bytes[0];
        let from_rank = bytes[1];
        let to_file = bytes[2];
        let to_rank = bytes[3];

        if !(b'a'..=b'h').contains(&from_file)
            || !(b'1'..=b'8').contains(&from_rank)
            || !(b'a'..=b'h').contains(&to_file)
            || !(b'1'..=b'8').contains(&to_rank)
        {
            panic!("Invalid UCI square: {}", mv);
        }

        let from = ((from_rank - b'1') * 8 + (from_file - b'a')) as u8;
        let to = ((to_rank - b'1') * 8 + (to_file - b'a')) as u8;

        let color = match self.side_to_move {
            Color::White => 0,
            Color::Black => 1,
        };

        let from_mask = 1u64 << from;
        let to_mask = 1u64 << to;

        // Find the piece moving
        let mut piece = None;

        for p in 0..6 {
            if self.pieces[color][p] & from_mask != 0 {
                piece = Some(p);
                break;
            }
        }

        let piece = piece.expect("No piece on source square");

        // Handle capture
        let enemy = 1 - color;

        if self.by_color[enemy] & to_mask != 0 {
            for p in 0..6 {
                if self.pieces[enemy][p] & to_mask != 0 {
                    self.pieces[enemy][p] &= !to_mask;
                    break;
                }
            }

            self.by_color[enemy] &= !to_mask;
        }
        
        // Move piece
        self.pieces[color][piece] &= !from_mask;
        self.pieces[color][piece] |= to_mask;

        self.by_color[color] &= !from_mask;
        self.by_color[color] |= to_mask;

        self.occupied &= !from_mask;
        self.occupied |= to_mask;

        self.by_color[1 - color] &= !to_mask;

        // Update en passant
        self.en_passant = None;

        // Halfmove clock
        if piece == PAWN || self.by_color[enemy] & to_mask != 0 {
            self.halfmove_clock = 0;
        } else {
            self.halfmove_clock += 1;
        }

        // Change side
        self.side_to_move = match self.side_to_move {
            Color::White => Color::Black,
            Color::Black => Color::White,
        };

        if self.side_to_move == Color::White {
            self.fullmove_number += 1;
        }
    }
}