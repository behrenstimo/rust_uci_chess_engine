use crate::{board::{Board, mailbox_piece}, constants::*, context::Ctx, movegen::attacks::*};

pub struct KingInfo {
    pub king_square: usize,
    pub checkers: u64,
    pub pinned: u64,
    pub check_mask: u64,
}

impl KingInfo {
    pub fn init(ctx: &Ctx, board: &Board) -> Self {
        let us: Color = board.side_to_move;
        let them: Color = us ^ 1;
        let king_square: usize = board.pieces[us][KING].trailing_zeros() as usize;
        let checkers: u64 = attackers_to(ctx, board, king_square, them);

        Self {
            king_square: king_square,
            checkers: checkers,
            pinned: calculate_pinned(ctx, board, king_square, us),
            check_mask: check_mask(board, king_square, checkers)
        }
    }
}

#[inline(always)]
fn attackers_to(ctx: &Ctx, board: &Board, sq: usize, attacker: Color) -> u64 {
    let diagonal_attackers: u64 = board.pieces[attacker][QUEEN] | board.pieces[attacker][BISHOP];
    let orthogonal_attackers: u64 = board.pieces[attacker][QUEEN] | board.pieces[attacker][ROOK];
    let occ = board.occupied;

    board.pieces[attacker][PAWN] & PAWN_ATTACKS[attacker ^ 1][sq] |
    board.pieces[attacker][KNIGHT] & KNIGHT_ATTACKS[sq] |
    diagonal_attackers & ctx.magic.bishop_attacks(sq, occ) |
    orthogonal_attackers & ctx.magic.rook_attacks(sq, occ) |
    board.pieces[attacker][KING] & KING_ATTACKS[sq]
}

#[inline(always)]
fn calculate_pinned(ctx: &Ctx, board: &Board, king_sq: usize, side: Color) -> u64 {
    let us = side as usize;
    let them = side ^ 1 as usize;

    let our_pieces = board.by_color[us];

    let enemy_rooks = board.pieces[them][ROOK];
    let enemy_bishops = board.pieces[them][BISHOP];
    let enemy_queens = board.pieces[them][QUEEN];

    let occupied_without_us =
        board.occupied ^ our_pieces;

    let mut pinned = 0u64;

    // Potential rook/queen pinners.
    let rook_snipers =
        ctx.magic.rook_attacks(king_sq, occupied_without_us)
        & (enemy_rooks | enemy_queens);

    // Potential bishop/queen pinners.
    let bishop_snipers =
        ctx.magic.bishop_attacks(king_sq, occupied_without_us)
        & (enemy_bishops | enemy_queens);

    let mut snipers = rook_snipers | bishop_snipers;

    while snipers != 0 {
        let sniper_sq = snipers.trailing_zeros() as usize;

        let blockers = BETWEEN[king_sq][sniper_sq] & our_pieces;

        // Exactly one friendly piece between king and sniper.
        if blockers.count_ones() == 1 {
            pinned |= blockers;
        }

        snipers &= snipers - 1;
    }

    pinned
}

#[inline(always)]
fn check_mask(board: &Board, king_sq: usize, checkers: u64) -> u64 {
    match checkers.count_ones() {
        0 => u64::MAX,

        2.. => 0,

        1 => {
            let checker_sq = checkers.trailing_zeros() as usize;
            let piece_type = mailbox_piece(board.mailbox[checker_sq]);

            match piece_type {
                ROOK | BISHOP | QUEEN => {
                    BETWEEN[king_sq][checker_sq]
                        | (1u64 << checker_sq)
                }

                _ => {
                    1u64 << checker_sq
                }
            }
        }

        _ => unreachable!(),
    }
}