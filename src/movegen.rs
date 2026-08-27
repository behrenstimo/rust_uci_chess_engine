pub mod moves;
pub mod attacks;
pub mod sliders;

use crate::{board::*, constants::*, context::Ctx, movegen::{attacks::{KING_ATTACKS, KNIGHT_ATTACKS}, moves::*}};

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
    println!("Legal Moves: {}", moves.len);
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

    serialize_moves(single & !RANK_8, 8,  QUIET, moves, 0);
    serialize_moves(double, 16, QUIET | DOUBLE_PUSH, moves, 0);

    serialize_captures(cap_left & !RANK_8, 7, CAPTURE, moves, board.mailbox);
    serialize_captures(cap_right & !RANK_8, 9, CAPTURE, moves, board.mailbox);

    serialize_promotions(single & RANK_8, 8, 0, moves);
    serialize_capture_promotions(cap_left & RANK_8, 7, CAPTURE, moves, board.mailbox);
    serialize_capture_promotions(cap_right & RANK_8, 9, CAPTURE, moves, board.mailbox);

    if let Some(ep) = board.en_passant {
        let ep_bb = 1u64 << ep;
        let to = ep;

        if att_left & ep_bb != 0 {
            add_move(moves, to.wrapping_sub(7), to, CAPTURE | EN_PASSANT, PAWN as u8);
        }
        if att_right & ep_bb != 0 {
            add_move(moves, to.wrapping_sub(9), to, CAPTURE | EN_PASSANT, PAWN as u8);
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

    serialize_captures_add(cap_left & !RANK_1, 9, CAPTURE, moves, board.mailbox);
    serialize_captures_add(cap_right & !RANK_1, 7, CAPTURE, moves, board.mailbox);

    serialize_promotions_add(single & RANK_1, 8, 0, moves);
    serialize_capture_promotions_add(cap_left & RANK_1, 9, CAPTURE, moves, board.mailbox);
    serialize_capture_promotions_add(cap_right & RANK_1, 7, CAPTURE, moves, board.mailbox);

    if let Some(ep) = board.en_passant {
        let ep_bb = 1u64 << ep;
        let to  = ep;

        if att_left & ep_bb != 0 {
            add_move(moves, to.wrapping_add(9), to, CAPTURE | EN_PASSANT, 0);
        }
        if att_right & ep_bb != 0 {
            add_move(moves, to.wrapping_add(7), to, CAPTURE | EN_PASSANT, 0);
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
            let to = pop_lsb(&mut captures);
            add_move(moves, from, to, CAPTURE, board.mailbox[to as usize]);
        }

        while quiets != 0 {
            add_move(moves, from, pop_lsb(&mut quiets), QUIET, 0);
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

        while captures != 0 {
            let to = pop_lsb(&mut captures);
            add_move(moves, from, to, CAPTURE, board.mailbox[to as usize]);
        }

        while quiets != 0 {
            add_move(moves, from, pop_lsb(&mut quiets), QUIET, 0);
        }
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

        while captures != 0 {
            let to = pop_lsb(&mut captures);
            add_move(moves, from, to, CAPTURE, board.mailbox[to as usize]);
        }

        while quiets != 0 {
            add_move(moves, from, pop_lsb(&mut quiets), QUIET, 0);
        }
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

        while captures != 0 {
            let to = pop_lsb(&mut captures);
            add_move(moves, from, to, CAPTURE, board.mailbox[to as usize]);
        }

        while quiets != 0 {
            add_move(moves, from, pop_lsb(&mut quiets), QUIET, 0);
        }
    }
}

fn generate_king(ctx: &Ctx, board: &Board, moves: &mut MoveList) {
    let us   = board.side_to_move as usize;
    let them = us ^ 1;
    let own  = board.by_color[us];
    let occ  = board.occupied;
    let from    = board.pieces[us][KING].trailing_zeros() as u8;
    let attacks = KING_ATTACKS[from as usize] & !own;

    let mut candidates = attacks;
    while candidates != 0 {
        let to = pop_lsb(&mut candidates);
        let occ_after = (occ ^ (1u64 << from)) | (1u64 << to);
        if !is_attacked(ctx, board, to as usize, them, occ_after) {
            if board.by_color[them] & (1u64 << to) != 0 {
                add_move(moves, from, to, CAPTURE, board.mailbox[to as usize]);
            } else {
                add_move(moves, from, to, QUIET, 0);
            }
        }
    }
}

fn generate_castling(ctx: &Ctx, board: &Board, moves: &mut MoveList) {
    let us  = board.side_to_move as usize;
    let occ = board.occupied;
    let king_sq = board.pieces[us][KING].trailing_zeros() as usize;

    if is_attacked(ctx, board, king_sq, us ^ 1, occ) {
        return;
    }

    if us == WHITE {
        generate_castling_side(
            ctx, board, moves,
            WHITE,
            WHITE_KINGSIDE,
            crate::board::E1 as usize, crate::board::G1 as usize,
            (1u64 << crate::board::F1) | (1u64 << crate::board::G1),
            &[crate::board::F1 as usize, crate::board::G1 as usize],
        );
        generate_castling_side(
            ctx, board, moves,
            WHITE,
            WHITE_QUEENSIDE,
            crate::board::E1 as usize, crate::board::C1 as usize,
            (1u64 << crate::board::D1) | (1u64 << crate::board::C1) | (1u64 << crate::board::B1),
            &[crate::board::D1 as usize, crate::board::C1 as usize],
        );
    } else {
        generate_castling_side(
            ctx, board, moves,
            BLACK,
            BLACK_KINGSIDE,
            crate::board::E8 as usize, crate::board::G8 as usize,
            (1u64 << crate::board::F8) | (1u64 << crate::board::G8),
            &[crate::board::F8 as usize, crate::board::G8 as usize],
        );
        generate_castling_side(
            ctx, board, moves,
            BLACK,
            BLACK_QUEENSIDE,
            crate::board::E8 as usize, crate::board::C8 as usize,
            (1u64 << crate::board::D8) | (1u64 << crate::board::C8) | (1u64 << crate::board::B8),
            &[crate::board::D8 as usize, crate::board::C8 as usize],
        );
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

    add_move(moves, king_from as u8, king_to as u8, CASTLING, 0);
}

#[inline(always)]
pub fn pop_lsb(bb: &mut u64) -> u8 {
    let sq = bb.trailing_zeros() as u8;
    *bb &= *bb - 1;
    sq
}

#[inline(always)]
pub fn add_move(moves: &mut MoveList, from: u8, to: u8, flags: Flag, captured: u8) {
    moves.push(Move::new(from, to, flags, captured));
}

#[inline(always)]
fn add_promotions(moves: &mut MoveList, from: u8, to: u8, base_flag: Flag, captured: u8) {
    add_move(moves, from, to, base_flag | PROMOTE_QUEEN, captured);
    add_move(moves, from, to, base_flag | PROMOTE_KNIGHT, captured);
    add_move(moves, from, to, base_flag | PROMOTE_ROOK, captured);
    add_move(moves, from, to, base_flag | PROMOTE_BISHOP, captured);
}

#[inline(always)]
fn serialize_moves(mut bb: u64, offset: u8, flag: Flag, moves: &mut MoveList, captured: u8) {
    while bb != 0 {
        let to = pop_lsb(&mut bb);
        add_move(moves, to.wrapping_sub(offset), to, flag, captured);
    }
}

#[inline(always)]
fn serialize_captures(mut bb: u64, offset: u8, flag: Flag, moves: &mut MoveList,  mailbox: [u8; 64]) {
    while bb != 0 {
        let to = pop_lsb(&mut bb);
        add_move(moves, to.wrapping_sub(offset), to, flag, mailbox[to as usize]);
    }
}

#[inline(always)]
fn serialize_moves_add(mut bb: u64, offset: u8, flag: Flag, moves: &mut MoveList) {
    while bb != 0 {
        let to = pop_lsb(&mut bb);
        add_move(moves, to.wrapping_add(offset), to, flag, 0);
    }
}

#[inline(always)]
fn serialize_captures_add(mut bb: u64, offset: u8, flag: Flag, moves: &mut MoveList, mailbox: [u8; 64]) {
    while bb != 0 {
        let to = pop_lsb(&mut bb);
        add_move(moves, to.wrapping_add(offset), to, flag, mailbox[to as usize]);
    }
}

#[inline(always)]
fn serialize_promotions(mut bb: u64, offset: u8, base_flag: Flag, moves: &mut MoveList) {
    while bb != 0 {
        let to = pop_lsb(&mut bb);
        add_promotions(moves, to.wrapping_sub(offset), to, base_flag, 0);
    }
}

#[inline(always)]
fn serialize_capture_promotions(mut bb: u64, offset: u8, base_flag: Flag, moves: &mut MoveList, mailbox: [u8; 64]) {
    while bb != 0 {
        let to = pop_lsb(&mut bb);
        add_promotions(moves, to.wrapping_sub(offset), to, base_flag, mailbox[to as usize]);
    }
}

#[inline(always)]
fn serialize_promotions_add(mut bb: u64, offset: u8, base_flag: Flag, moves: &mut MoveList) {
    while bb != 0 {
        let to = pop_lsb(&mut bb);
        add_promotions(moves, to.wrapping_add(offset), to, base_flag, 0);
    }
}

#[inline(always)]
fn serialize_capture_promotions_add(mut bb: u64, offset: u8, base_flag: Flag, moves: &mut MoveList, mailbox: [u8; 64]) {
    while bb != 0 {
        let to = pop_lsb(&mut bb);
        add_promotions(moves, to.wrapping_add(offset), to, base_flag, mailbox[to as usize]);
    }
}