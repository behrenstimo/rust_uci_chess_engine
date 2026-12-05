pub mod castlingrights;
pub mod history;
pub mod zobrist;

use std::{fmt};

use crate::{board::{castlingrights::CastlingRights, history::IrreversibleState}, constants::*, evaluation::{EvalScore, Evaluation, PSQT}, movegen::{attacks::PAWN_ATTACKS, moves::Move}};

#[derive(Clone, PartialEq, Eq, Debug)]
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
    /// Zobrist hash of the pawns only (for the pawn hash table of the evaluation).
    pub pawn_key: u64,
    /// Material + piece-square sum from White's view (see evaluation::PSQT), kept up to date like the hash.
    pub psqt: EvalScore,
    /// Hashes of all earlier positions (game + search path), for repetition detection.
    pub history: Vec<u64>,
}

#[inline(always)]
pub fn mailbox_encode(color: usize, piece: PieceType) -> u8 {
    ((color as u8) << 3) | (piece as u8)
}

#[inline(always)]
pub fn mailbox_color(val: u8) -> usize { (val >> 3) as usize }

#[inline(always)]
pub fn mailbox_piece(val: u8) -> PieceType { (val & 0x7) as PieceType }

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

        let mut board = Self {
            pieces,
            occupied,
            by_color,
            mailbox,
            side_to_move: WHITE,
            castling: CastlingRights::ALL,
            en_passant: None,
            halfmove_clock: 0,
            fullmove_number: 1, // FEN standard: starts at 1
            hash: 0,
            pawn_key: Self::calculate_pawn_key(&pieces),
            psqt: Evaluation::psqt(&pieces),
            history: Vec::with_capacity(512),
        };

        board.hash = board.calculate_hash();
        board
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
                'K' => rights |= WHITE_KINGSIDE,
                'Q' => rights |= WHITE_QUEENSIDE,
                'k' => rights |= BLACK_KINGSIDE,
                'q' => rights |= BLACK_QUEENSIDE,
                '-' => {}
                _   => panic!("invalid castling char '{c}'"),
            }
        }

        // Drop castling rights whose king or rook is not on its home square,
        // otherwise movegen would castle with a non-existent rook.
        let has = |color: usize, piece: PieceType, sq: Square| pieces[color][piece] & bb(sq) != 0;
        if !(has(WHITE, KING, E1) && has(WHITE, ROOK, H1)) { rights &= !WHITE_KINGSIDE; }
        if !(has(WHITE, KING, E1) && has(WHITE, ROOK, A1)) { rights &= !WHITE_QUEENSIDE; }
        if !(has(BLACK, KING, E8) && has(BLACK, ROOK, H8)) { rights &= !BLACK_KINGSIDE; }
        if !(has(BLACK, KING, E8) && has(BLACK, ROOK, A8)) { rights &= !BLACK_QUEENSIDE; }

        let en_passant = if ep == "-" {
            None
        } else {
            let b = ep.as_bytes();
            let file = (b[0] - b'a') as usize;
            let rank = (b[1] - b'1') as usize;
            let ep_sq = (rank * 8 + file) as u8;
            // Same convention as make_move: only keep the square if a pawn can capture there.
            Self::ep_if_capturable(&pieces, side_to_move ^ 1, ep_sq)
        };

        let mailbox = Self::build_mailbox(&pieces);

        let mut board = Self {
            pieces,
            occupied,
            by_color,
            mailbox,
            side_to_move,
            castling: CastlingRights(rights),
            en_passant,
            halfmove_clock: halfmove.parse().unwrap_or(0),
            fullmove_number: fullmove.parse().unwrap_or(1),
            hash: 0,
            pawn_key: Self::calculate_pawn_key(&pieces),
            psqt: Evaluation::psqt(&pieces),
            history: Vec::with_capacity(512),
        };

        board.hash = board.calculate_hash();
        board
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

    /// Returns `Some(ep_sq)` if a pawn of `mover`'s opponent could capture en passant
    /// on `ep_sq`, otherwise `None`. Keeping the square only when it matters makes
    /// otherwise identical positions hash equally (TT hits, repetition detection).
    #[inline(always)]
    fn ep_if_capturable(pieces: &[[u64; 6]; 2], mover: Color, ep_sq: u8) -> Option<u8> {
        if PAWN_ATTACKS[mover][ep_sq as usize] & pieces[mover ^ 1][PAWN] != 0 {
            Some(ep_sq)
        } else {
            None
        }
    }

    /// Converts a move in UCI notation (e.g. "e2e4", "e7e8q") into a `Move` for this position.
    /// The move is assumed to be legal.
    pub fn parse_uci_move(&self, uci: &str) -> Move {
        let bytes = uci.as_bytes();
        debug_assert!(bytes.len() >= 4, "invalid uci move '{uci}'");

        let from = (bytes[1] - b'1') * 8 + (bytes[0] - b'a');
        let to   = (bytes[3] - b'1') * 8 + (bytes[2] - b'a');

        let moving = self.mailbox[from as usize];
        debug_assert!(moving != EMPTY, "no piece on source square of '{uci}'");
        let piece    = mailbox_piece(moving);
        let target   = self.mailbox[to as usize];
        let distance = (to as i32 - from as i32).abs();

        let promotion = match bytes.get(4) {
            Some(b'q') => Some(PROMOTE_QUEEN),
            Some(b'r') => Some(PROMOTE_ROOK),
            Some(b'b') => Some(PROMOTE_BISHOP),
            Some(b'n') => Some(PROMOTE_KNIGHT),
            _ => None,
        };

        if let Some(promo) = promotion {
            return if target != EMPTY {
                Move::new(from, to, CAPTURE | promo, target)
            } else {
                Move::new(from, to, promo, 0)
            };
        }
        if target != EMPTY {
            return Move::new(from, to, CAPTURE, target);
        }
        if piece == PAWN && self.en_passant == Some(to) && distance != 8 && distance != 16 {
            return Move::new(from, to, CAPTURE | EN_PASSANT, PAWN as u8);
        }
        if piece == PAWN && distance == 16 {
            return Move::new(from, to, QUIET | DOUBLE_PUSH, 0);
        }
        if piece == KING && distance == 2 {
            return Move::new(from, to, CASTLING, 0);
        }
        Move::new(from, to, QUIET, 0)
    }

    pub fn make_move_uci(&mut self, mv: &str) {
        let mv = self.parse_uci_move(mv);
        self.make_move(mv);
    }

    pub fn make_move(&mut self, mv: Move) -> IrreversibleState {
        // ── Save irreversible state ────────────────────────────────────────
        self.history.push(self.hash);

        let saved = IrreversibleState {
            castling:       self.castling,
            en_passant:     self.en_passant,
            halfmove_clock: self.halfmove_clock,
            hash:           self.hash,
            pawn_key:       self.pawn_key,
            psqt:           self.psqt,
        };

        let us   = self.side_to_move;
        let them = us ^ 1;

        let from  = mv.from();
        let to    = mv.to();
        let piece = mailbox_piece(self.mailbox[from]);
        let flags = mv.flags();

        let from_bb = 1u64 << from;
        let to_bb   = 1u64 << to;

        let mut hash = self.hash ^ ZOBRIST.side;

        // Old castling rights / en passant file
        hash ^= ZOBRIST.castling[self.castling.bits()];
        if let Some(ep_sq) = self.en_passant {
            hash ^= ZOBRIST.ep_file[ep_sq as usize & 7];
            self.en_passant = None;
        }

        // ── Halfmove clock ─────────────────────────────────────────────────
        if piece == PAWN || mv.is_capture() {
            self.halfmove_clock = 0;
        } else {
            self.halfmove_clock = self.halfmove_clock.saturating_add(1);
        }

        // ── Normal capture (en passant is handled below) ───────────────────
        if flags & CAPTURE != 0 && flags != CAPTURE | EN_PASSANT {
            let cap = mv.captured();
            self.pieces[them][cap] ^= to_bb;
            self.by_color[them]    ^= to_bb;
            self.occupied          ^= to_bb;
            hash ^= ZOBRIST.piece[them][cap][to];
            self.psqt -= PSQT[them][cap][to];
            if cap == PAWN {
                self.pawn_key ^= ZOBRIST.piece[them][PAWN][to];
            }
        }

        // ── Move the piece ─────────────────────────────────────────────────
        self.pieces[us][piece] ^= from_bb | to_bb;
        self.by_color[us]      ^= from_bb | to_bb;
        self.occupied          ^= from_bb | to_bb;
        self.mailbox[from]      = EMPTY;
        self.mailbox[to]        = mailbox_encode(us, piece);
        hash ^= ZOBRIST.piece[us][piece][from] ^ ZOBRIST.piece[us][piece][to];
        self.psqt += PSQT[us][piece][to] - PSQT[us][piece][from];
        if piece == PAWN {
            self.pawn_key ^= ZOBRIST.piece[us][PAWN][from] ^ ZOBRIST.piece[us][PAWN][to];
        }

        // ── Special moves ──────────────────────────────────────────────────
        if flags & (DOUBLE_PUSH | EN_PASSANT | CASTLING | PROMOTION_MASK) != 0 {
            if flags == QUIET | DOUBLE_PUSH {
                let ep_sq = ((from + to) / 2) as u8;
                self.en_passant = Self::ep_if_capturable(&self.pieces, us, ep_sq);
            } else if flags == CAPTURE | EN_PASSANT {
                // Remove the captured pawn (one rank behind the target)
                let cap_sq = if us == WHITE { to - 8 } else { to + 8 };
                let cap_bb = 1u64 << cap_sq;
                self.pieces[them][PAWN] ^= cap_bb;
                self.by_color[them]     ^= cap_bb;
                self.occupied           ^= cap_bb;
                self.mailbox[cap_sq]     = EMPTY;
                hash ^= ZOBRIST.piece[them][PAWN][cap_sq];
                self.pawn_key ^= ZOBRIST.piece[them][PAWN][cap_sq];
                self.psqt -= PSQT[them][PAWN][cap_sq];
            } else if flags == CASTLING {
                // Move the rook; the king was already moved above
                let (rook_from, rook_to) = castling_rook_squares(to);
                let rook_bb = (1u64 << rook_from) | (1u64 << rook_to);
                self.pieces[us][ROOK] ^= rook_bb;
                self.by_color[us]     ^= rook_bb;
                self.occupied         ^= rook_bb;
                self.mailbox[rook_from] = EMPTY;
                self.mailbox[rook_to]   = mailbox_encode(us, ROOK);
                hash ^= ZOBRIST.piece[us][ROOK][rook_from] ^ ZOBRIST.piece[us][ROOK][rook_to];
                self.psqt += PSQT[us][ROOK][rook_to] - PSQT[us][ROOK][rook_from];
            } else if flags & PROMOTION_MASK != 0 {
                // Replace the pawn that just arrived with the promoted piece
                let promoted = mv.promoted();
                self.pieces[us][PAWN]     ^= to_bb;
                self.pieces[us][promoted] ^= to_bb;
                self.mailbox[to]           = mailbox_encode(us, promoted);
                hash ^= ZOBRIST.piece[us][PAWN][to] ^ ZOBRIST.piece[us][promoted][to];
                self.psqt += PSQT[us][promoted][to] - PSQT[us][PAWN][to];
                self.pawn_key ^= ZOBRIST.piece[us][PAWN][to];
            }
        }

        // ── Castling rights: king/rook moved or rook captured ──────────────
        self.castling.update(from, to);
        hash ^= ZOBRIST.castling[self.castling.bits()];

        if let Some(ep_sq) = self.en_passant {
            hash ^= ZOBRIST.ep_file[ep_sq as usize & 7];
        }

        // ── Flip side to move ──────────────────────────────────────────────
        self.side_to_move = them;
        self.fullmove_number += us as u16; // +1 after Black's move
        self.hash = hash;

        saved
    }

    /// Passes the turn (null move pruning). The halfmove clock restarts, so repetition
    /// detection does not look past the null move: earlier positions are not reachable.
    pub fn make_null_move(&mut self) -> IrreversibleState {
        self.history.push(self.hash);
        let saved = IrreversibleState {
            castling:       self.castling,
            en_passant:     self.en_passant,
            halfmove_clock: self.halfmove_clock,
            hash:           self.hash,
            pawn_key:       self.pawn_key,
            psqt:           self.psqt,
        };

        self.hash ^= ZOBRIST.side;
        if let Some(ep_sq) = self.en_passant.take() {
            self.hash ^= ZOBRIST.ep_file[ep_sq as usize & 7];
        }
        self.halfmove_clock = 0;
        self.side_to_move ^= 1;
        saved
    }

    pub fn unmake_null_move(&mut self, saved: IrreversibleState) {
        self.history.pop();
        self.en_passant     = saved.en_passant;
        self.halfmove_clock = saved.halfmove_clock;
        self.hash           = saved.hash;
        self.side_to_move ^= 1;
    }

    pub fn unmake_move(&mut self, mv: Move, saved: IrreversibleState) {
        self.history.pop();

        // ── Restore irreversible fields ────────────────────────────────────
        self.castling       = saved.castling;
        self.en_passant     = saved.en_passant;
        self.halfmove_clock = saved.halfmove_clock;
        self.hash           = saved.hash;
        self.pawn_key       = saved.pawn_key;
        self.psqt           = saved.psqt;

        let us   = self.side_to_move ^ 1;
        let them = us ^ 1;
        self.side_to_move = us;
        self.fullmove_number -= us as u16;

        let from    = mv.from();
        let to      = mv.to();
        let from_bb = 1u64 << from;
        let to_bb   = 1u64 << to;
        let flags   = mv.flags();

        // After a promotion the piece on `to` is the promoted piece; swap it back to a pawn.
        let piece = if flags & PROMOTION_MASK != 0 {
            self.pieces[us][mv.promoted()] ^= to_bb;
            self.pieces[us][PAWN]          ^= to_bb;
            PAWN
        } else {
            mailbox_piece(self.mailbox[to])
        };

        // ── Move the piece back ────────────────────────────────────────────
        self.pieces[us][piece] ^= from_bb | to_bb;
        self.by_color[us]      ^= from_bb | to_bb;
        self.occupied          ^= from_bb | to_bb;
        self.mailbox[from]      = mailbox_encode(us, piece);
        self.mailbox[to]        = EMPTY;

        if flags & CAPTURE != 0 {
            if flags == CAPTURE | EN_PASSANT {
                let cap_sq = if us == WHITE { to - 8 } else { to + 8 };
                let cap_bb = 1u64 << cap_sq;
                self.pieces[them][PAWN] |= cap_bb;
                self.by_color[them]     |= cap_bb;
                self.occupied           |= cap_bb;
                self.mailbox[cap_sq]     = mailbox_encode(them, PAWN);
            } else {
                let cap = mv.captured();
                self.pieces[them][cap] |= to_bb;
                self.by_color[them]    |= to_bb;
                self.occupied          |= to_bb;
                self.mailbox[to]        = mailbox_encode(them, cap);
            }
        } else if flags == CASTLING {
            let (rook_from, rook_to) = castling_rook_squares(to);
            let rook_bb = (1u64 << rook_from) | (1u64 << rook_to);
            self.pieces[us][ROOK] ^= rook_bb;
            self.by_color[us]     ^= rook_bb;
            self.occupied         ^= rook_bb;
            self.mailbox[rook_from] = mailbox_encode(us, ROOK);
            self.mailbox[rook_to]   = EMPTY;
        }
    }

    /// True if the current position already occurred since the last capture or pawn move.
    /// A single earlier occurrence counts, which is the usual convention inside a search.
    pub fn is_repetition(&self) -> bool {
        let n = self.history.len();
        let limit = (self.halfmove_clock as usize).min(n);
        // Same side to move and at least 4 plies back (2 plies cannot repeat a position).
        let mut back = 4;
        while back <= limit {
            if self.history[n - back] == self.hash {
                return true;
            }
            back += 2;
        }
        false
    }

    /// Repetition rule for a search whose root position has history index `root`
    /// (= `history.len()` at the root): one earlier occurrence at or after the root
    /// is enough (the side to move could repeat again), but positions from the game
    /// before the root only count on their third occurrence.
    pub fn is_search_repetition(&self, root: usize) -> bool {
        let n = self.history.len();
        let limit = (self.halfmove_clock as usize).min(n);
        let mut before_root = 0;
        let mut back = 4;
        while back <= limit {
            let index = n - back;
            if self.history[index] == self.hash {
                if index >= root {
                    return true;
                }
                before_root += 1;
                if before_root == 2 {
                    return true;
                }
            }
            back += 2;
        }
        false
    }

    /// Draw by repetition or by the fifty-move rule.
    #[inline(always)]
    pub fn is_draw(&self) -> bool {
        self.halfmove_clock >= 100 || self.is_repetition()
    }

    pub fn calculate_pawn_key(pieces: &[[u64; 6]; 2]) -> u64 {
        let mut key = 0;
        for color in 0..2 {
            let mut bb = pieces[color][PAWN];
            while bb != 0 {
                let sq = bb.trailing_zeros() as usize;
                bb &= bb - 1;
                key ^= ZOBRIST.piece[color][PAWN][sq];
            }
        }
        key
    }

    pub fn calculate_hash(&self) -> u64 {
        let mut hash = 0u64;

        for color in 0..2 {
            for piece in 0..6 {
                let mut bb = self.pieces[color][piece];

                while bb != 0 {
                    let sq = bb.trailing_zeros() as usize;
                    bb &= bb - 1;

                    hash ^= ZOBRIST.piece[color][piece][sq];
                }
            }
        }

        if self.side_to_move == BLACK {
            hash ^= ZOBRIST.side;
        }

        hash ^= ZOBRIST.castling[self.castling.bits()];

        if let Some(ep_sq) = self.en_passant {
            hash ^= ZOBRIST.ep_file[(ep_sq & 7) as usize];
        }

        hash
    }
}

/// Rook (from, to) squares for a castling move, given the king's destination.
#[inline(always)]
fn castling_rook_squares(king_to: usize) -> (usize, usize) {
    match king_to as u8 {
        G1 => (H1 as usize, F1 as usize),
        C1 => (A1 as usize, D1 as usize),
        G8 => (H8 as usize, F8 as usize),
        C8 => (A8 as usize, D8 as usize),
        _ => unreachable!("invalid castling king destination"),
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