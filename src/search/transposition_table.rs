use crate::{constants::*, movegen::moves::Move};

#[derive(Copy, Clone)]
pub struct TTEntry {
    pub key: u64,
    pub depth: i8,
    pub score: i16,
    pub bound: Bound,
    pub best_move: Move,
}

#[derive(Copy, Clone)]
pub struct TTProbe {
    pub cutoff: Option<i32>,
    pub best_move: Move,
}

#[derive(Copy, Clone, PartialEq, Eq)]
pub enum Bound {
    Exact,
    Lower,
    Upper,
}

pub struct TranspositionTable {
    entries: Vec<TTEntry>,
}

impl TranspositionTable {
    pub fn new(size: usize) -> Self {
        Self {
            entries: vec![TTEntry::default(); size],
        }
    }

    #[inline(always)]
    pub fn index(&self, hash: u64) -> usize {
        hash as usize & (self.entries.len() - 1)
    }

    #[inline(always)]
    pub fn store(
        &mut self,
        key: u64,
        depth: i32,
        score: i32,
        bound: Bound,
        best_move: Move,
        ply: i32,
    ) {
        let index = self.index(key);
        self.entries[index] = TTEntry {
            key,
            depth: depth as i8,
            score: score_to_tt(score, ply) as i16,
            bound,
            best_move,
        };
    }

    #[inline(always)]
    pub fn probe(&self, key: u64, depth: i32, ply: i32, alpha: i32, beta: i32) -> TTProbe {
        let entry = self.entries[self.index(key)];

        if entry.key != key {
            return TTProbe {
                cutoff: None,
                best_move: Move::NULL,
            };
        }

        let best_move = entry.best_move;

        if (entry.depth as i32) < depth {
            return TTProbe {
                cutoff: None,
                best_move,
            };
        }

        let score = score_from_tt(entry.score as i32, ply);

        let usable = match entry.bound {
            Bound::Exact => Some(score),

            Bound::Lower if score >= beta => Some(score),

            Bound::Upper if score <= alpha => Some(score),

            _ => None,
        };

        TTProbe {
            cutoff: usable,
            best_move,
        }
    }
}

fn score_to_tt(score: i32, ply: i32) -> i32 {
    if score >= MATE - MAX_PLY {
        score + ply
    } else if score <= -MATE + MAX_PLY {
        score - ply
    } else {
        score
    }
}

fn score_from_tt(score: i32, ply: i32) -> i32 {
    if score >= MATE - MAX_PLY {
        score - ply
    } else if score <= -MATE + MAX_PLY {
        score + ply
    } else {
        score
    }
}

impl Default for TTEntry {
    fn default() -> Self {
        Self {
            key: 0,
            depth: -1,
            score: 0,
            bound: Bound::Exact,
            best_move: Move::NULL,
        }
    }
}
