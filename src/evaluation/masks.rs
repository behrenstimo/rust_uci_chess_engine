//! Precomputed square sets for the evaluation.

use crate::constants::*;

pub const FILE_A: u64 = 0x0101_0101_0101_0101;

/// All squares of the file of a square.
pub static FILE: [u64; 64] = {
    let mut table = [0; 64];
    let mut sq = 0;
    while sq < 64 {
        table[sq] = FILE_A << (sq % 8);
        sq += 1;
    }
    table
};

/// The files next to the file of a square.
pub static ADJACENT_FILES: [u64; 64] = {
    let mut table = [0; 64];
    let mut sq = 0;
    while sq < 64 {
        let file = sq % 8;
        if file > 0 { table[sq] |= FILE_A << (file - 1); }
        if file < 7 { table[sq] |= FILE_A << (file + 1); }
        sq += 1;
    }
    table
};

/// The squares in front of a square (from the view of `color`), on its file.
pub static FORWARD_FILE: [[u64; 64]; 2] = {
    let mut table = [[0; 64]; 2];
    let mut sq = 0;
    while sq < 64 {
        table[WHITE][sq] = forward_ranks(WHITE, sq) & (FILE_A << (sq % 8));
        table[BLACK][sq] = forward_ranks(BLACK, sq) & (FILE_A << (sq % 8));
        sq += 1;
    }
    table
};

/// The squares an enemy pawn must not be on for a pawn on this square to be passed:
/// in front of it on its own and the adjacent files.
pub static PASSED_SPAN: [[u64; 64]; 2] = {
    let mut table = [[0; 64]; 2];
    let mut sq = 0;
    while sq < 64 {
        let files = (FILE_A << (sq % 8)) | ADJACENT_FILES[sq];
        table[WHITE][sq] = forward_ranks(WHITE, sq) & files;
        table[BLACK][sq] = forward_ranks(BLACK, sq) & files;
        sq += 1;
    }
    table
};

/// All squares on the ranks in front of a square (from the view of `color`).
const fn forward_ranks(color: Color, sq: usize) -> u64 {
    let rank = sq / 8;
    if color == WHITE {
        if rank == 7 { 0 } else { !0u64 << (8 * (rank + 1)) }
    } else {
        if rank == 0 { 0 } else { !0u64 >> (8 * (8 - rank)) }
    }
}

/// Rank of a square from the view of `color` (0 = own back rank).
#[inline(always)]
pub fn relative_rank(color: Color, sq: usize) -> usize {
    if color == WHITE { sq / 8 } else { 7 - sq / 8 }
}

/// Number of king moves between two squares.
#[inline(always)]
pub fn distance(a: usize, b: usize) -> i32 {
    let files = (a % 8).abs_diff(b % 8);
    let ranks = (a / 8).abs_diff(b / 8);
    files.max(ranks) as i32
}

/// All squares attacked by the given pawns of `color`.
#[inline(always)]
pub fn pawn_attacks(color: Color, pawns: u64) -> u64 {
    let not_a = !FILE_A;
    let not_h = !(FILE_A << 7);
    if color == WHITE {
        ((pawns & not_a) << 7) | ((pawns & not_h) << 9)
    } else {
        ((pawns & not_a) >> 9) | ((pawns & not_h) >> 7)
    }
}
