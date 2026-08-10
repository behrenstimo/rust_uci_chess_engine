mod attacks;
pub(crate) mod sliders;
use std::fmt::{Write, write};
use std::{println, writeln};

use crate::{board::*, context::Ctx, movegen::attacks::{KING_ATTACKS, KNIGHT_ATTACKS}};

pub const RANK_1: u64 = 0x0000_0000_0000_00FF;
pub const RANK_3: u64 = 0x0000_0000_00FF_0000;
pub const RANK_6: u64 = 0x0000_FF00_0000_0000;
pub const RANK_8: u64 = 0xFF00_0000_0000_0000;
pub const FILE_A: u64 = 0x0101_0101_0101_0101;
pub const FILE_H: u64 = 0x8080_8080_8080_8080;

pub const PAWN_ATTACKS_LEFT:  u64 = !FILE_A;
pub const PAWN_ATTACKS_RIGHT: u64 = !FILE_H;

pub type Flag = u8;
pub const PROMOTE_TO_QUEEN:  Flag = 0b0000_0100;
pub const PROMOTE_TO_ROOK:   Flag = 0b0000_0101;
pub const PROMOTE_TO_BISHOP: Flag = 0b0000_0110;
pub const PROMOTE_TO_KNIGHT: Flag = 0b0000_0111;
pub const QUIET:             Flag = 0b0000_1000;
pub const CAPTURE:           Flag = 0b0001_0000;
pub const DOUBLE_PUSH:       Flag = 0b0010_0000;
pub const EN_PASSANT:        Flag = 0b0100_0000;
pub const CASTLING:          Flag = 0b1000_0000;

#[inline(always)]
fn pop_lsb(bb: &mut u64) -> u8 {
    let sq = bb.trailing_zeros() as u8;
    *bb &= *bb - 1;
    sq
}

#[inline(always)]
fn add_move(moves: &mut MoveList, from: u8, to: u8, flags: Flag) {
    moves.push(Move::new(from, to, flags));
}

#[inline(always)]
fn add_promotions(moves: &mut MoveList, from: u8, to: u8, base_flag: Flag) {
    add_move(moves, from, to, base_flag | PROMOTE_TO_QUEEN);
    add_move(moves, from, to, base_flag | PROMOTE_TO_KNIGHT);
    add_move(moves, from, to, base_flag | PROMOTE_TO_ROOK);
    add_move(moves, from, to, base_flag | PROMOTE_TO_BISHOP);
}

#[inline(always)]
fn serialize_moves(mut bb: u64, offset: u8, flag: Flag, moves: &mut MoveList) {
    while bb != 0 {
        let to = pop_lsb(&mut bb);
        add_move(moves, to.wrapping_sub(offset), to, flag);
    }
}

#[inline(always)]
fn serialize_moves_add(mut bb: u64, offset: u8, flag: Flag, moves: &mut MoveList) {
    while bb != 0 {
        let to = pop_lsb(&mut bb);
        add_move(moves, to.wrapping_add(offset), to, flag);
    }
}

#[inline(always)]
fn serialize_promotions(mut bb: u64, offset: u8, base_flag: Flag, moves: &mut MoveList) {
    while bb != 0 {
        let to = pop_lsb(&mut bb);
        add_promotions(moves, to.wrapping_sub(offset), to, base_flag);
    }
}

#[inline(always)]
fn serialize_promotions_add(mut bb: u64, offset: u8, base_flag: Flag, moves: &mut MoveList) {
    while bb != 0 {
        let to = pop_lsb(&mut bb);
        add_promotions(moves, to.wrapping_add(offset), to, base_flag);
    }
}

pub fn generate_moves(ctx: &Ctx, board: &Board, moves: &mut MoveList) {
    moves.len = 0;

    if board.side_to_move == WHITE {
        generate_white_pawns(board, moves);
    } else {
        generate_black_pawns(board, moves);
    }
    
    generate_knights(board, moves);
    
    generate_bishops(ctx, board, moves);
    
    generate_rooks(ctx, board, moves);
    
    generate_queens(ctx, board, moves);
    
    generate_king(ctx, board, moves);
    
    generate_castling(ctx, board, moves);
    
}

fn generate_white_pawns(board: &Board, moves: &mut MoveList) {
    let pawns = board.pieces[WHITE][PAWN];
    let empty = !board.occupied;
    let them = board.by_color[BLACK];

    let single = (pawns << 8) & empty;
    let double = ((single & RANK_3) << 8) & empty;

    let att_left = (pawns << 7) & PAWN_ATTACKS_LEFT;
    let att_right = (pawns << 9) & PAWN_ATTACKS_RIGHT;
    let cap_left = att_left  & them;
    let cap_right = att_right & them;

    serialize_moves(single & !RANK_8, 8,  QUIET, moves);
    serialize_moves(double, 16, QUIET | DOUBLE_PUSH, moves);

    serialize_moves(cap_left & !RANK_8, 7, CAPTURE, moves);
    serialize_moves(cap_right & !RANK_8, 9, CAPTURE, moves);

    serialize_promotions(single & RANK_8, 8, 0, moves);
    serialize_promotions(cap_left & RANK_8, 7, CAPTURE, moves);
    serialize_promotions(cap_right & RANK_8, 9, CAPTURE, moves);

    if let Some(ep) = board.en_passant {
        let ep_bb = 1u64 << ep;
        let to = ep;

        if att_left & ep_bb != 0 {
            add_move(moves, to.wrapping_sub(7), to, CAPTURE | EN_PASSANT);
        }
        if att_right & ep_bb != 0 {
            add_move(moves, to.wrapping_sub(9), to, CAPTURE | EN_PASSANT);
        }
    }
}

fn generate_black_pawns(board: &Board, moves: &mut MoveList) {
    let pawns = board.pieces[BLACK][PAWN];
    let empty = !board.occupied;
    let them  = board.by_color[WHITE];

    let single = (pawns >> 8) & empty;
    let double = ((single & RANK_6) >> 8) & empty;

    let att_left = (pawns >> 9) & PAWN_ATTACKS_RIGHT;
    let att_right = (pawns >> 7) & PAWN_ATTACKS_LEFT;
    let cap_left = att_left  & them;
    let cap_right = att_right & them;

    serialize_moves_add(single & !RANK_1, 8,  QUIET, moves);
    serialize_moves_add(double, 16, QUIET | DOUBLE_PUSH, moves);

    serialize_moves_add(cap_left & !RANK_1, 9, CAPTURE, moves);
    serialize_moves_add(cap_right & !RANK_1, 7, CAPTURE, moves);

    serialize_promotions_add(single & RANK_1, 8, 0, moves);
    serialize_promotions_add(cap_left & RANK_1, 9, CAPTURE, moves);
    serialize_promotions_add(cap_right & RANK_1, 7, CAPTURE, moves);

    if let Some(ep) = board.en_passant {
        let ep_bb = 1u64 << ep;
        let to  = ep;

        if att_left & ep_bb != 0 {
            add_move(moves, to.wrapping_add(9), to, CAPTURE | EN_PASSANT);
        }
        if att_right & ep_bb != 0 {
            add_move(moves, to.wrapping_add(7), to, CAPTURE | EN_PASSANT);
        }
    }
}

fn generate_knights(board: &Board, moves: &mut MoveList) {
    let us = board.side_to_move;
    let own = board.by_color[us];
    let their = board.by_color[us ^ 1];
    let mut knights = board.pieces[us][KNIGHT];

    while knights != 0 {
        let from = pop_lsb(&mut knights);
        let attacks = KNIGHT_ATTACKS[from as usize] & !own;

        let mut captures = attacks & their;
        let mut quiets = attacks & !their;

        while captures != 0 {
            add_move(moves, from, pop_lsb(&mut captures), CAPTURE);
        }

        while quiets != 0 {
            add_move(moves, from, pop_lsb(&mut quiets), QUIET);
        }
    }
}

fn generate_bishops(ctx: &Ctx, board: &Board, moves: &mut MoveList) {
     let us   = board.side_to_move as usize;
    let own  = board.by_color[us];
    let them = board.by_color[us ^ 1];
    let occ  = board.occupied;
    let mut bishops = board.pieces[us][BISHOP];

    while bishops != 0 {
        let from    = pop_lsb(&mut bishops);
        let attacks = ctx.magic.bishop_attacks(from as usize, occ) & !own;

        let mut captures = attacks & them;
        let mut quiets   = attacks & !them;

        while captures != 0 { add_move(moves, from, pop_lsb(&mut captures), CAPTURE); }
        while quiets   != 0 { add_move(moves, from, pop_lsb(&mut quiets),   QUIET);   }
    }
}

fn generate_rooks(ctx: &Ctx, board: &Board, moves: &mut MoveList) {
    let us   = board.side_to_move as usize;
    let own  = board.by_color[us];
    let them = board.by_color[us ^ 1];
    let occ  = board.occupied;
    let mut rooks = board.pieces[us][ROOK];

    while rooks != 0 {
        let from    = pop_lsb(&mut rooks);
        let attacks = ctx.magic.rook_attacks(from as usize, occ) & !own;

        let mut captures = attacks & them;
        let mut quiets   = attacks & !them;

        while captures != 0 { add_move(moves, from, pop_lsb(&mut captures), CAPTURE); }
        while quiets   != 0 { add_move(moves, from, pop_lsb(&mut quiets),   QUIET);   }
    }
}

fn generate_queens(ctx: &Ctx, board: &Board, moves: &mut MoveList) {
    let us   = board.side_to_move as usize;
    let own  = board.by_color[us];
    let them = board.by_color[us ^ 1];
    let occ  = board.occupied;
    let mut queens = board.pieces[us][QUEEN];

    while queens != 0 {
        let from    = pop_lsb(&mut queens);
        let attacks = ctx.magic.queen_attacks(from as usize, occ) & !own;

        let mut captures = attacks & them;
        let mut quiets   = attacks & !them;

        while captures != 0 { add_move(moves, from, pop_lsb(&mut captures), CAPTURE); }
        while quiets   != 0 { add_move(moves, from, pop_lsb(&mut quiets),   QUIET);   }
    }
}

fn generate_king(ctx: &Ctx, board: &Board, moves: &mut MoveList) {
    let us   = board.side_to_move as usize;
    let them = us ^ 1;
    let own  = board.by_color[us];
    let occ  = board.occupied;

    let from    = board.pieces[us][KING].trailing_zeros() as u8;
    // All squares the king can step to that aren't occupied by own pieces
    let attacks = KING_ATTACKS[from as usize] & !own;

    let mut candidates = attacks;
    while candidates != 0 {
        let to = pop_lsb(&mut candidates);
        // The king vacates `from` before we test — remove it from occupancy
        // so that x-ray attacks behind the king are correctly detected.
        let occ_after = (occ ^ (1u64 << from)) | (1u64 << to);
        if !is_attacked(ctx, board, to as usize, them, occ_after) {
            let flag = if board.by_color[them] & (1u64 << to) != 0 {
                CAPTURE
            } else {
                QUIET
            };
            add_move(moves, from, to, flag);
        }
    }
}

fn generate_castling(ctx: &Ctx, board: &Board, moves: &mut MoveList) {
    let us  = board.side_to_move as usize;
    let occ = board.occupied;

    // Pre-check: king must not currently be in check.
    // If it is, castling is illegal regardless of rights.
    let king_sq = board.pieces[us][KING].trailing_zeros() as usize;
    if is_attacked(ctx, board, king_sq, us ^ 1, occ) {
        return;
    }

    if us == WHITE {
        generate_castling_side(
            ctx, board, moves,
            WHITE,
            CastlingRights::WHITE_KINGSIDE,
            crate::board::E1 as usize, crate::board::G1 as usize, crate::board::F1 as usize,
            // Squares that must be empty between king and rook
            (1u64 << crate::board::F1) | (1u64 << crate::board::G1),
            // Squares the king passes through that must not be attacked
            // (king travels e1→f1→g1, we already checked e1 above)
            &[crate::board::F1 as usize, crate::board::G1 as usize],
        );
        generate_castling_side(
            ctx, board, moves,
            WHITE,
            CastlingRights::WHITE_QUEENSIDE,
            crate::board::E1 as usize, crate::board::C1 as usize, crate::board::D1 as usize,
            // b1 must also be empty even though the king doesn't pass through it
            (1u64 << crate::board::D1) | (1u64 << crate::board::C1) | (1u64 << crate::board::B1),
            &[crate::board::D1 as usize, crate::board::C1 as usize],
        );
    } else {
        generate_castling_side(
            ctx, board, moves,
            BLACK,
            CastlingRights::BLACK_KINGSIDE,
            crate::board::E8 as usize, crate::board::G8 as usize, crate::board::F8 as usize,
            (1u64 << crate::board::F8) | (1u64 << crate::board::G8),
            &[crate::board::F8 as usize, crate::board::G8 as usize],
        );
        generate_castling_side(
            ctx, board, moves,
            BLACK,
            CastlingRights::BLACK_QUEENSIDE,
            crate::board::E8 as usize, crate::board::C8 as usize, crate::board::D8 as usize,
            (1u64 << crate::board::D8) | (1u64 << crate::board::C8) | (1u64 << crate::board::B8),
            &[crate::board::D8 as usize, crate::board::C8 as usize],
        );
    }
}

pub struct MoveList {
    pub moves:[Move; 256],
    pub len: usize,
}

impl MoveList {
    #[inline(always)]
    pub fn push(&mut self, mv: Move) {
        self.moves[self.len] = mv;
        self.len += 1;
    }
}

#[derive(Copy, Clone)]
pub struct Move(pub u32);

impl Move {
    #[inline(always)]
    pub const fn new(from: u8, to: u8, flags: u8) -> Self {
        Self(
            (from as u32)
                | ((to as u32) << 6)
                | ((flags as u32) << 12)
        )
    }

    #[inline(always)]
    pub const fn from(self) -> u8 {
        (self.0 & 0x3F) as u8
    }

    #[inline(always)]
    pub const fn to(self) -> u8 {
        ((self.0 >> 6) & 0x3F) as u8
    }

    #[inline(always)]
    pub const fn flags(self) -> u8 {
        ((self.0 >> 12) & 0xF) as u8
    }

    pub fn to_uci(self) -> String {
        let from = self.from();
        let to = self.to();

        let mut result = String::with_capacity(5);

        result.push((b'a' + from % 8) as char);
        result.push((b'1' + from / 8) as char);
        result.push((b'a' + to % 8) as char);
        result.push((b'1' + to / 8) as char);

        match self.flags() {
            PROMOTE_TO_KNIGHT => result.push('n'),
            PROMOTE_TO_BISHOP => result.push('b'),
            PROMOTE_TO_ROOK   => result.push('r'),
            PROMOTE_TO_QUEEN  => result.push('q'),
            _ => {}
        }

        result
    }
}

#[inline]
pub fn is_attacked(ctx: &Ctx, board: &Board, sq: usize, attacker: usize, occ: u64) -> bool {
    let their = board.by_color[attacker];

    // Pawn attacks — check from the defender's perspective
    // (would a pawn of MY color standing on sq attack one of THEIR pawns?)
    let pawn_attacks = if attacker == WHITE {
        // White pawns attack upward: their pawn on sq-7 or sq-9 attacks sq
        ((1u64 << sq) >> 7) & !FILE_H |   // pawn to the right attacks left
        ((1u64 << sq) >> 9) & !FILE_A     // pawn to the left attacks right
    } else {
        // Black pawns attack downward
        ((1u64 << sq) << 7) & !FILE_A |
        ((1u64 << sq) << 9) & !FILE_H
    };
    if pawn_attacks & board.pieces[attacker][PAWN] != 0 { return true; }

    // Knight
    if KNIGHT_ATTACKS[sq] & board.pieces[attacker][KNIGHT] != 0 { return true; }

    // King (needed to prevent kings from walking adjacent to each other)
    if KING_ATTACKS[sq] & board.pieces[attacker][KING] != 0 { return true; }

    // Sliding pieces — use magic lookups with the hypothetical occupancy
    let bishop_rays = ctx.magic.bishop_attacks(sq, occ);
    if bishop_rays & (board.pieces[attacker][BISHOP] | board.pieces[attacker][QUEEN]) != 0 {
        return true;
    }

    let rook_rays = ctx.magic.rook_attacks(sq, occ);
    if rook_rays & (board.pieces[attacker][ROOK] | board.pieces[attacker][QUEEN]) != 0 {
        return true;
    }

    false
}

#[inline(always)]
fn generate_castling_side(
    ctx:            &Ctx,
    board:          &Board,
    moves:          &mut MoveList,
    us:             usize,
    right_bit:      u8,
    king_from:      usize,
    king_to:        usize,
    transit_sq:     usize, // square the king passes through (f1/d1/f8/d8)
    empty_mask:     u64,   // all squares between king and rook must be empty
    no_attack_sqs:  &[usize], // king's path must not be attacked
) {
    // 1. Castling right must still be available
    if board.castling.0 & right_bit == 0 {
        return;
    }
    // 2. All squares between king and rook must be empty
    if board.occupied & empty_mask != 0 {
        return;
    }
    // 3. King must not pass through or land on an attacked square
    //    (king_from already checked by the caller)
    let them = us ^ 1;
    for &sq in no_attack_sqs {
        if is_attacked(ctx, board, sq, them, board.occupied) {
            return;
        }
    }

    add_move(moves, king_from as u8, king_to as u8, CASTLING);
}
