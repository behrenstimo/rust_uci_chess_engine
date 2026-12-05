use crate::{constants::*, movegen::moves::Move};

/// 16 bytes: two entries share one 32-byte bucket.
#[derive(Copy, Clone)]
pub struct TTEntry {
    pub key: u64,
    pub best_move: Move,
    pub score: i16,
    pub depth: i8,
    /// Bits 0-1: bound, bits 2-7: search generation.
    gen_bound: u8,
}

#[derive(Copy, Clone)]
pub struct TTProbe {
    pub cutoff: Option<i32>,
    pub best_move: Move,
}

#[derive(Copy, Clone, PartialEq, Eq)]
pub enum Bound {
    Exact = 0,
    Lower = 1,
    Upper = 2,
}

/// Slot 0 keeps the deepest entry (of the current search), slot 1 is always replaced.
/// One bucket = one memory access per probe.
#[derive(Copy, Clone)]
#[repr(align(32))]
struct Bucket {
    entries: [TTEntry; 2],
}

pub struct TranspositionTable {
    buckets: Vec<Bucket>,
    generation: u8,
}

const GENERATION_STEP: u8 = 1 << 2;
const BOUND_MASK: u8 = 0b11;

impl TranspositionTable {
    /// `size` is the number of entries; it is rounded down to a power of two.
    pub fn new(size: usize) -> Self {
        let buckets = (size / 2).max(1);
        let buckets = 1usize << (usize::BITS - 1 - buckets.leading_zeros());
        Self {
            buckets: vec![Bucket { entries: [TTEntry::default(); 2] }; buckets],
            generation: 0,
        }
    }

    /// Removes all entries (ucinewgame, bench).
    pub fn clear(&mut self) {
        self.buckets.fill(Bucket { entries: [TTEntry::default(); 2] });
        self.generation = 0;
    }

    /// Call once per `go`: entries of older searches become preferred victims.
    pub fn new_search(&mut self) {
        self.generation = self.generation.wrapping_add(GENERATION_STEP);
    }

    /// Starts loading the bucket of `hash` into the cache, so a later probe does not wait for memory.
    #[inline(always)]
    pub fn prefetch(&self, hash: u64) {
        #[cfg(target_arch = "x86_64")]
        // SAFETY: prefetching is only a hint and never faults; the address is inside the table.
        unsafe {
            use std::arch::x86_64::{_mm_prefetch, _MM_HINT_T0};
            _mm_prefetch::<_MM_HINT_T0>(self.buckets.as_ptr().add(self.index(hash)) as *const i8);
        }
    }

    #[inline(always)]
    fn index(&self, hash: u64) -> usize {
        hash as usize & (self.buckets.len() - 1)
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
        let generation = self.generation;
        let index = self.index(key);
        let bucket = &mut self.buckets[index];
        let deep = bucket.entries[0];

        let slot = if deep.key == key {
            // Same position: keep a deeper result of the current search in slot 0.
            if depth >= deep.depth as i32 || deep.generation() != generation { 0 } else { 1 }
        } else if depth >= deep.depth as i32 || deep.generation() != generation {
            0
        } else {
            1
        };

        let old = bucket.entries[slot];
        // A store without a move (e.g. quiescence) must not erase a known best move.
        let best_move = if best_move.is_null() && old.key == key { old.best_move } else { best_move };

        bucket.entries[slot] = TTEntry {
            key,
            best_move,
            score: score_to_tt(score, ply) as i16,
            depth: depth.clamp(i8::MIN as i32, i8::MAX as i32) as i8,
            gen_bound: generation | bound as u8,
        };
    }

    #[inline(always)]
    pub fn probe(&self, key: u64, depth: i32, ply: i32, alpha: i32, beta: i32) -> TTProbe {
        let bucket = &self.buckets[self.index(key)];

        let entry = if bucket.entries[0].key == key {
            bucket.entries[0]
        } else if bucket.entries[1].key == key {
            bucket.entries[1]
        } else {
            return TTProbe { cutoff: None, best_move: Move::NULL };
        };

        let best_move = entry.best_move;

        if (entry.depth as i32) < depth {
            return TTProbe { cutoff: None, best_move };
        }

        let score = score_from_tt(entry.score as i32, ply);

        let usable = match entry.bound() {
            Bound::Exact => Some(score),
            Bound::Lower if score >= beta => Some(score),
            Bound::Upper if score <= alpha => Some(score),
            _ => None,
        };

        TTProbe { cutoff: usable, best_move }
    }
}

impl TTEntry {
    #[inline(always)]
    fn generation(&self) -> u8 {
        self.gen_bound & !BOUND_MASK
    }

    #[inline(always)]
    fn bound(&self) -> Bound {
        match self.gen_bound & BOUND_MASK {
            0 => Bound::Exact,
            1 => Bound::Lower,
            _ => Bound::Upper,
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
            best_move: Move::NULL,
            score: 0,
            depth: i8::MIN,
            gen_bound: Bound::Exact as u8,
        }
    }
}
