pub mod moves;
pub mod attacks;
pub mod sliders;
pub mod king_info;

use crate::{board::*, constants::*, context::Ctx, movegen::{attacks::*, king_info::KingInfo, moves::*}};

/// Generates all legal moves.
pub fn generate_legal_moves(ctx: &Ctx, board: &Board, moves: &mut MoveList) {
    generate::<true>(ctx, board, moves);
}

/// Generates all legal captures (including capture-promotions and en passant).
pub fn generate_captures(ctx: &Ctx, board: &Board, moves: &mut MoveList) {
    generate::<false>(ctx, board, moves);
}

/// Shared generator. `QUIETS == false` only produces captures; the order of the
/// generated moves is the same as filtering the full move list.
#[inline(always)]
fn generate<const QUIETS: bool>(ctx: &Ctx, board: &Board, moves: &mut MoveList) {
    moves.len = 0;

    let king_info = KingInfo::init(ctx, board);
    let num_checkers = king_info.checkers.count_ones();

    generate_king::<QUIETS>(ctx, board, moves, &king_info);

    // Double check: only king moves are legal.
    if num_checkers > 1 {
        return;
    }

    if board.side_to_move == WHITE {
        generate_pawns::<WHITE, QUIETS>(ctx, board, moves, &king_info);
    } else {
        generate_pawns::<BLACK, QUIETS>(ctx, board, moves, &king_info);
    }

    generate_pieces::<KNIGHT, QUIETS>(ctx, board, moves, &king_info);
    generate_pieces::<BISHOP, QUIETS>(ctx, board, moves, &king_info);
    generate_pieces::<ROOK, QUIETS>(ctx, board, moves, &king_info);
    generate_pieces::<QUEEN, QUIETS>(ctx, board, moves, &king_info);

    if QUIETS && num_checkers == 0 {
        generate_castling(ctx, board, moves);
    }
}

/// Pinned pieces that are allowed to move along their pin ray.
/// A pinned piece can never resolve a check, so none of them may move while in check.
#[inline(always)]
fn movable_pinned(king_info: &KingInfo) -> u64 {
    if king_info.checkers == 0 { king_info.pinned } else { 0 }
}

// ── Pawns ─────────────────────────────────────────────────────────────────────

/// Shifts a bitboard `n` squares towards the opponent's side.
#[inline(always)]
fn forward<const US: usize>(bb: u64, n: u32) -> u64 {
    if US == WHITE { bb << n } else { bb >> n }
}

/// Origin square of a pawn move that went `offset` squares forward to `to`.
#[inline(always)]
fn pawn_origin<const US: usize>(to: u8, offset: u8) -> u8 {
    if US == WHITE { to - offset } else { to + offset }
}

fn generate_pawns<const US: usize, const QUIETS: bool>(
    ctx: &Ctx,
    board: &Board,
    moves: &mut MoveList,
    king_info: &KingInfo,
) {
    let pawns = board.pieces[US][PAWN];
    let unpinned = pawns & !king_info.pinned;

    add_pawn_moves::<US, QUIETS>(board, moves, unpinned, king_info.check_mask);

    let mut pinned = pawns & movable_pinned(king_info);
    while pinned != 0 {
        let sq = pop_lsb(&mut pinned) as usize;
        let pin_ray = LINE[king_info.king_square][sq];
        add_pawn_moves::<US, QUIETS>(board, moves, 1u64 << sq, king_info.check_mask & pin_ray);
    }

    if let Some(ep) = board.en_passant {
        let ep_bb = 1u64 << ep;
        // Our pawns attacking the ep square = squares a THEM-pawn on ep would attack.
        let candidates = pawns & PAWN_ATTACKS[US ^ 1][ep as usize];
        let captured_sq = pawn_origin::<US>(ep, 8);

        // In check, en passant must capture the checking pawn or block the check.
        let addresses_check = king_info.checkers == 0
            || ((1u64 << captured_sq) | ep_bb) & king_info.check_mask != 0;

        if candidates != 0 && addresses_check {
            let mut bb = candidates & unpinned;
            while bb != 0 {
                let from = pop_lsb(&mut bb);
                if is_ep_legal(ctx, board, from, ep, captured_sq, king_info) {
                    add_move(moves, from, ep, CAPTURE | EN_PASSANT, PAWN as u8);
                }
            }

            bb = candidates & movable_pinned(king_info);
            while bb != 0 {
                let from = pop_lsb(&mut bb);
                let pin_ray = LINE[king_info.king_square][from as usize];
                if pin_ray & ep_bb != 0 && is_ep_legal(ctx, board, from, ep, captured_sq, king_info) {
                    add_move(moves, from, ep, CAPTURE | EN_PASSANT, PAWN as u8);
                }
            }
        }
    }
}

/// Adds the pushes, captures and promotions of the pawns in `from_set` whose target
/// lies in `target_mask` (check mask, combined with the pin ray for pinned pawns).
#[inline(always)]
fn add_pawn_moves<const US: usize, const QUIETS: bool>(
    board: &Board,
    moves: &mut MoveList,
    from_set: u64,
    target_mask: u64,
) {
    // Capture offsets towards the a-file and towards the h-file.
    let (left, right): (u8, u8) = if US == WHITE { (7, 9) } else { (9, 7) };
    let promo_rank = if US == WHITE { RANK_8 } else { RANK_1 };
    let double_rank = if US == WHITE { RANK_3 } else { RANK_6 };

    let them = board.by_color[US ^ 1];
    let mailbox = &board.mailbox;

    let cap_left = forward::<US>(from_set, left as u32) & !FILE_H & them & target_mask;
    let cap_right = forward::<US>(from_set, right as u32) & !FILE_A & them & target_mask;

    let mut single = 0;
    if QUIETS {
        let empty = !board.occupied;
        let single_raw = forward::<US>(from_set, 8) & empty;
        single = single_raw & target_mask;
        let double = forward::<US>(single_raw & double_rank, 8) & empty & target_mask;

        serialize_pawn_moves::<US>(single & !promo_rank, 8, QUIET, moves);
        serialize_pawn_moves::<US>(double, 16, QUIET | DOUBLE_PUSH, moves);
    }

    serialize_pawn_captures::<US>(cap_left & !promo_rank, left, moves, mailbox);
    serialize_pawn_captures::<US>(cap_right & !promo_rank, right, moves, mailbox);

    if QUIETS {
        serialize_pawn_promotions::<US>(single & promo_rank, 8, 0, moves, mailbox);
    }

    serialize_pawn_promotions::<US>(cap_left & promo_rank, left, CAPTURE, moves, mailbox);
    serialize_pawn_promotions::<US>(cap_right & promo_rank, right, CAPTURE, moves, mailbox);
}

#[inline(always)]
fn serialize_pawn_moves<const US: usize>(mut bb: u64, offset: u8, flag: Flag, moves: &mut MoveList) {
    while bb != 0 {
        let to = pop_lsb(&mut bb);
        add_move(moves, pawn_origin::<US>(to, offset), to, flag, 0);
    }
}

#[inline(always)]
fn serialize_pawn_captures<const US: usize>(mut bb: u64, offset: u8, moves: &mut MoveList, mailbox: &[u8; 64]) {
    while bb != 0 {
        let to = pop_lsb(&mut bb);
        add_move(moves, pawn_origin::<US>(to, offset), to, CAPTURE, mailbox[to as usize]);
    }
}

#[inline(always)]
fn serialize_pawn_promotions<const US: usize>(
    mut bb: u64,
    offset: u8,
    base_flag: Flag,
    moves: &mut MoveList,
    mailbox: &[u8; 64],
) {
    while bb != 0 {
        let to = pop_lsb(&mut bb);
        let captured = if base_flag & CAPTURE != 0 { mailbox[to as usize] } else { 0 };
        add_promotions(moves, pawn_origin::<US>(to, offset), to, base_flag, captured);
    }
}

/// En passant can expose the king along the rank, because two pawns leave it at once.
#[inline(always)]
fn is_ep_legal(ctx: &Ctx, board: &Board, from: u8, to: u8, captured_sq: u8, king_info: &KingInfo) -> bool {
    if RANKS[king_info.king_square] != RANKS[from as usize] {
        return true;
    }

    let them = board.side_to_move ^ 1;
    let occ_after = (board.occupied & !(1u64 << from) & !(1u64 << captured_sq)) | (1u64 << to);
    let rank_attackers = board.pieces[them][ROOK] | board.pieces[them][QUEEN];
    ctx.magic.rook_attacks(king_info.king_square, occ_after) & rank_attackers == 0
}

// ── Knights, bishops, rooks, queens ───────────────────────────────────────────

#[inline(always)]
fn piece_attacks<const PIECE: PieceType>(ctx: &Ctx, sq: usize, occ: u64) -> u64 {
    match PIECE {
        KNIGHT => KNIGHT_ATTACKS[sq],
        BISHOP => ctx.magic.bishop_attacks(sq, occ),
        ROOK => ctx.magic.rook_attacks(sq, occ),
        QUEEN => ctx.magic.queen_attacks(sq, occ),
        _ => unreachable!(),
    }
}

fn generate_pieces<const PIECE: PieceType, const QUIETS: bool>(
    ctx: &Ctx,
    board: &Board,
    moves: &mut MoveList,
    king_info: &KingInfo,
) {
    let us = board.side_to_move;
    let pieces = board.pieces[us][PIECE];
    let check_mask = king_info.check_mask;

    let mut unpinned = pieces & !king_info.pinned;
    while unpinned != 0 {
        let from = pop_lsb(&mut unpinned);
        let targets = piece_attacks::<PIECE>(ctx, from as usize, board.occupied) & check_mask;
        add_piece_moves::<QUIETS>(board, moves, from, targets);
    }

    // A pinned knight can never move.
    if PIECE != KNIGHT {
        let mut pinned = pieces & movable_pinned(king_info);
        while pinned != 0 {
            let from = pop_lsb(&mut pinned);
            let pin_ray = LINE[king_info.king_square][from as usize];
            let targets = piece_attacks::<PIECE>(ctx, from as usize, board.occupied) & check_mask & pin_ray;
            add_piece_moves::<QUIETS>(board, moves, from, targets);
        }
    }
}

#[inline(always)]
fn add_piece_moves<const QUIETS: bool>(board: &Board, moves: &mut MoveList, from: u8, targets: u64) {
    let mut captures = targets & board.by_color[board.side_to_move ^ 1];
    while captures != 0 {
        let to = pop_lsb(&mut captures);
        add_move(moves, from, to, CAPTURE, board.mailbox[to as usize]);
    }

    if QUIETS {
        let mut quiets = targets & !board.occupied;
        while quiets != 0 {
            add_move(moves, from, pop_lsb(&mut quiets), QUIET, 0);
        }
    }
}

// ── King ──────────────────────────────────────────────────────────────────────

fn generate_king<const QUIETS: bool>(ctx: &Ctx, board: &Board, moves: &mut MoveList, king_info: &KingInfo) {
    let us = board.side_to_move;
    let them = us ^ 1;
    let from = king_info.king_square;
    let their_pieces = board.by_color[them];

    // Remove the king so sliders "see through" the square it is leaving.
    let occ_without_king = board.occupied ^ (1u64 << from);

    let mut targets = KING_ATTACKS[from] & if QUIETS { !board.by_color[us] } else { their_pieces };
    while targets != 0 {
        let to = pop_lsb(&mut targets);
        if !is_attacked(ctx, board, to as usize, them, occ_without_king) {
            if their_pieces & (1u64 << to) != 0 {
                add_move(moves, from as u8, to, CAPTURE, board.mailbox[to as usize]);
            } else {
                add_move(moves, from as u8, to, QUIET, 0);
            }
        }
    }
}

/// Must only be called when not in check.
fn generate_castling(ctx: &Ctx, board: &Board, moves: &mut MoveList) {
    let us = board.side_to_move;
    let them = us ^ 1;
    let occ = board.occupied;

    let (kingside, queenside, king_from) = if us == WHITE {
        (WHITE_KINGSIDE, WHITE_QUEENSIDE, E1)
    } else {
        (BLACK_KINGSIDE, BLACK_QUEENSIDE, E8)
    };
    let rank_shift = king_from - E1; // 0 for White, 56 for Black

    // f/g must be empty and not attacked.
    if board.castling.0 & kingside != 0
        && occ & (0x60u64 << rank_shift) == 0
        && !is_attacked(ctx, board, (king_from + 1) as usize, them, occ)
        && !is_attacked(ctx, board, (king_from + 2) as usize, them, occ)
    {
        add_move(moves, king_from, king_from + 2, CASTLING, 0);
    }

    // b/c/d must be empty, only c/d must not be attacked.
    if board.castling.0 & queenside != 0
        && occ & (0x0Eu64 << rank_shift) == 0
        && !is_attacked(ctx, board, (king_from - 1) as usize, them, occ)
        && !is_attacked(ctx, board, (king_from - 2) as usize, them, occ)
    {
        add_move(moves, king_from, king_from - 2, CASTLING, 0);
    }
}

/// Is `sq` attacked by `attacker`, using `occ` as occupancy for the sliders?
#[inline(always)]
pub fn is_attacked(ctx: &Ctx, board: &Board, sq: usize, attacker: usize, occ: u64) -> bool {
    let p = &board.pieces[attacker];

    // A pawn of the defending color on `sq` attacks exactly the squares
    // from which an attacking pawn would attack `sq`.
    if PAWN_ATTACKS[attacker ^ 1][sq] & p[PAWN] != 0 { return true; }
    if KNIGHT_ATTACKS[sq] & p[KNIGHT] != 0 { return true; }
    if KING_ATTACKS[sq] & p[KING] != 0 { return true; }

    if ctx.magic.bishop_attacks(sq, occ) & (p[BISHOP] | p[QUEEN]) != 0 { return true; }
    ctx.magic.rook_attacks(sq, occ) & (p[ROOK] | p[QUEEN]) != 0
}

// ── Helpers ───────────────────────────────────────────────────────────────────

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
