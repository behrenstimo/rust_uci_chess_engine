//! Built-in opening book, so the engine does not always play the same openings.
//!
//! Two books, chosen at compile time:
//! - default: the named openings of the lichess opening database
//!   (<https://github.com/lichess-org/chess-openings>, CC0), converted to UCI notation:
//!   one opening per row, `eco<TAB>name<TAB>moves`, each row with weight 1.
//! - feature `masters-book`: lines from master games (lichess Masters database, 2200+ FIDE,
//!   over the board), built by tools/masters_book.py: `weight<TAB>moves` per row, so the
//!   book plays each move about as often as the masters do.
//!
//! Positions are looked up by hash (transpositions are found as well). A book move is
//! picked at random, weighted by the total weight of the rows that play it.

use std::collections::HashMap;

use rand::Rng;

use crate::{
    board::Board,
    context::Ctx,
    movegen::{generate_legal_moves, moves::{Move, MoveList}},
};

const LICHESS_OPENINGS: &str = include_str!("book/openings.tsv");
const MASTERS_OPENINGS: &str = include_str!("book/masters.tsv");
const OPENINGS: &str = if cfg!(feature = "masters-book") { MASTERS_OPENINGS } else { LICHESS_OPENINGS };

/// The engine itself only plays moves that at least 1/50 of the lines at a position
/// play. This skips rare sidelines (1.g4, 2.Ke2, ...), but the book still answers them.
const MIN_SHARE: u32 = 50;

pub struct OpeningBook {
    /// Position hash -> book moves with their weight.
    entries: HashMap<u64, Vec<(Move, u32)>>,
}

impl OpeningBook {
    pub fn new(ctx: &Ctx) -> Self {
        Self::from_rows(ctx, OPENINGS)
    }

    fn from_rows(ctx: &Ctx, rows: &str) -> Self {
        let mut entries: HashMap<u64, Vec<(Move, u32)>> = HashMap::new();
        for row in rows.lines() {
            let fields: Vec<&str> = row.split('\t').collect();
            let (weight, line) = match fields[..] {
                [_eco, _name, moves] => (1, moves),
                [weight, moves] => (weight.parse::<u32>().unwrap_or_else(|_| panic!("bad weight in \"{row}\"")), moves),
                _ => panic!("bad book row \"{row}\""),
            };
            let mut board = Board::startpos();
            for uci in line.split_whitespace() {
                let mv = board.parse_uci_move(uci);
                assert!(is_legal(ctx, &board, mv), "illegal book move {uci} in \"{row}\"");
                let moves = entries.entry(board.hash).or_default();
                match moves.iter_mut().find(|(m, _)| *m == mv) {
                    Some((_, w)) => *w += weight,
                    None => moves.push((mv, weight)),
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Both books load (every move legal) and open with one of the main first moves.
    #[test]
    fn both_books_load() {
        let ctx = Ctx::init();
        for rows in [LICHESS_OPENINGS, MASTERS_OPENINGS] {
            let book = OpeningBook::from_rows(&ctx, rows);
            let first: Vec<String> = book.entries[&Board::startpos().hash].iter()
                .filter(|(_, weight)| *weight > 0)
                .map(|(mv, _)| mv.to_uci())
                .collect();
            assert!(first.len() >= 3, "{first:?}");
            assert!(first.iter().all(|mv| ["e2e4", "d2d4", "c2c4", "g1f3"].contains(&mv.as_str())), "{first:?}");
        }
    }
}
