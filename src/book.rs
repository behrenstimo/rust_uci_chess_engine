//! Built-in opening book, so the engine does not always play the same openings.
//!
//! The lines are the named openings of the lichess opening database
//! (<https://github.com/lichess-org/chess-openings>, CC0), converted to UCI notation:
//! one opening per row, `eco<TAB>name<TAB>moves`.
//! Positions are looked up by hash (transpositions are found as well). A book move is
//! picked at random, weighted by the number of lines that play it.

use std::collections::HashMap;

use rand::Rng;

use crate::{
    board::Board,
    context::Ctx,
    movegen::{generate_legal_moves, moves::{Move, MoveList}},
};

const OPENINGS: &str = include_str!("book/openings.tsv");

/// The engine itself only plays moves that at least 1/50 of the lines at a position
/// play. This skips rare sidelines (1.g4, 2.Ke2, ...), but the book still answers them.
const MIN_SHARE: u32 = 50;

pub struct OpeningBook {
    /// Position hash -> book moves with their weight.
    entries: HashMap<u64, Vec<(Move, u32)>>,
}

impl OpeningBook {
    pub fn new(ctx: &Ctx) -> Self {
        let mut entries: HashMap<u64, Vec<(Move, u32)>> = HashMap::new();
        for row in OPENINGS.lines() {
            let line = row.rsplit('\t').next().unwrap_or_default();
            let mut board = Board::startpos();
            for uci in line.split_whitespace() {
                let mv = board.parse_uci_move(uci);
                assert!(is_legal(ctx, &board, mv), "illegal book move {uci} in \"{row}\"");
                let moves = entries.entry(board.hash).or_default();
                match moves.iter_mut().find(|(m, _)| *m == mv) {
                    Some((_, weight)) => *weight += 1,
                    None => moves.push((mv, 1)),
                }
                board.make_move(mv);
            }
        }
        for moves in entries.values_mut() {
            let total: u32 = moves.iter().map(|(_, weight)| weight).sum();
            for (_, weight) in moves.iter_mut() {
                if *weight * MIN_SHARE < total {
                    *weight = 0;
                }
            }
        }
        Self { entries }
    }

    /// A random book move for this position (weighted), or `None` if it is not in the book.
    pub fn pick(&self, ctx: &Ctx, board: &Board) -> Option<Move> {
        let moves = self.entries.get(&board.hash)?;
        let total: u32 = moves.iter().map(|(_, weight)| weight).sum();
        if total == 0 {
            return None;
        }
        let mut roll = rand::rng().random_range(0..total);
        let mv = moves.iter().find(|(_, weight)| {
            let hit = roll < *weight;
            roll = roll.saturating_sub(*weight);
            hit
        })?.0;
        // Guards against hash collisions with positions outside the book.
        is_legal(ctx, board, mv).then_some(mv)
    }
}

fn is_legal(ctx: &Ctx, board: &Board, mv: Move) -> bool {
    let mut moves = MoveList::default();
    generate_legal_moves(ctx, board, &mut moves);
    moves.moves[..moves.len].contains(&mv)
}
