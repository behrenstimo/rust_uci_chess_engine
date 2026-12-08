use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};

use crate::{constants::*, movegen::moves::Move};

/// One packed entry. `data` holds move (bits 0-31), score (32-47), depth (48-55)
/// and generation/bound (56-63). The other word holds the static evaluation (bits 0-15)
/// and bits 16-63 of the key (the low bits are implied by the bucket index in any table
/// of at least 2^16 buckets). It is stored xor'ed with the data, so an entry torn by two
/// threads writing at once fails the key check instead of being trusted (lockless hashing).
struct TTEntry {
    key_eval_xor_data: AtomicU64,
    data: AtomicU64,
}

#[derive(Copy, Clone)]
struct EntryData {
    /// Bits 16-63 of the key.
    key: u64,
    best_move: Move,
    score: i16,
    /// Static evaluation of the position, NO_EVAL if unknown (in check).
    eval: i16,
    depth: i8,
    /// Bits 0-1: bound, bits 2-7: search generation.
    gen_bound: u8,
}

#[derive(Copy, Clone)]
pub struct TTProbe {
    pub cutoff: Option<i32>,
    pub best_move: Move,
    /// The stored result, if the position was found (score adjusted to the ply).
    pub hit: Option<TTHit>,
}

#[derive(Copy, Clone)]
pub struct TTHit {
    pub score: i32,
    pub bound: Bound,
    pub depth: i32,
    /// Static evaluation of the position (saves evaluating it again), if stored.
    pub eval: Option<i32>,
}

#[derive(Copy, Clone, PartialEq, Eq)]
pub enum Bound {
    Exact = 0,
    Lower = 1,
    Upper = 2,
}

/// Slot 0 keeps the deepest entry (of the current search), slot 1 is always replaced.
/// One bucket = one memory access per probe.
#[repr(align(32))]
struct Bucket {
    entries: [TTEntry; 2],
}

/// Shared by all search threads; every method takes `&self`.
pub struct TranspositionTable {
    buckets: Vec<Bucket>,
    generation: AtomicU8,
}

const GENERATION_STEP: u8 = 1 << 2;
const BOUND_MASK: u8 = 0b11;
const EMPTY_DATA: u64 = (i8::MIN as u8 as u64) << 48;
/// Key bits stored in an entry.
const KEY_MASK: u64 = !0xFFFF;
/// Stored evaluation of an entry without one.
const NO_EVAL: i16 = i16::MIN;
/// The key/eval word of an empty entry: key bits 0, no evaluation.
const EMPTY_KEY_EVAL: u64 = NO_EVAL as u16 as u64;

impl TranspositionTable {
    /// `size` is the number of entries; it is rounded down to a power of two.
    pub fn new(size: usize) -> Self {
        let buckets = (size / 2).max(1);
        let buckets = 1usize << (usize::BITS - 1 - buckets.leading_zeros());
        Self {
            buckets: (0..buckets).map(|_| Bucket::empty()).collect(),
            generation: AtomicU8::new(0),
        }
    }

    /// Creates a table of about `mb` megabytes.
    pub fn with_mb(mb: usize) -> Self {
        Self::new(mb.max(1) * 1024 * 1024 / std::mem::size_of::<TTEntry>())
    }

    /// Removes all entries (ucinewgame, bench). Must not run during a search.
    pub fn clear(&self) {
        for bucket in &self.buckets {
            for entry in &bucket.entries {
                entry.write(EMPTY_DATA, EMPTY_KEY_EVAL);
            }
        }
        self.generation.store(0, Ordering::Relaxed);
    }

    /// Call once per `go`: entries of older searches become preferred victims.
    pub fn new_search(&self) {
        let generation = self.generation.load(Ordering::Relaxed);
        self.generation.store(generation.wrapping_add(GENERATION_STEP), Ordering::Relaxed);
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

    /// `eval` is the static evaluation of the position, if there is one (not in check).
    #[allow(clippy::too_many_arguments)]
    #[inline(always)]
    pub fn store(
        &self,
        hash: u64,
        depth: i32,
        score: i32,
        bound: Bound,
        best_move: Move,
        ply: i32,
        eval: Option<i32>,
    ) {
        let generation = self.generation.load(Ordering::Relaxed);
        let bucket = &self.buckets[self.index(hash)];
        let key = hash & KEY_MASK;
        let deep = bucket.entries[0].read();

        let slot = if deep.key == key {
            // Same position: keep a deeper result of the current search in slot 0.
            if depth >= deep.depth as i32 || deep.generation() != generation { 0 } else { 1 }
        } else if depth >= deep.depth as i32 || deep.generation() != generation {
            0
        } else {
            1
        };

        let old = if slot == 0 { deep } else { bucket.entries[1].read() };
        // A store without a move (e.g. quiescence) must not erase a known best move,
        // nor one without an evaluation a known evaluation.
        let best_move = if best_move.is_null() && old.key == key { old.best_move } else { best_move };
        let eval = match eval {
            Some(eval) if eval > NO_EVAL as i32 && eval <= i16::MAX as i32 => eval as i16,
            Some(_) => NO_EVAL,
            None if old.key == key => old.eval,
            None => NO_EVAL,
        };

        let entry = EntryData {
            key,
            best_move,
            score: score_to_tt(score, ply) as i16,
            eval,
            depth: depth.clamp(i8::MIN as i32, i8::MAX as i32) as i8,
            gen_bound: generation | bound as u8,
        };
        bucket.entries[slot].write(entry.pack(), key | eval as u16 as u64);
    }

    #[inline(always)]
    pub fn probe(&self, hash: u64, depth: i32, ply: i32, alpha: i32, beta: i32) -> TTProbe {
        let bucket = &self.buckets[self.index(hash)];
        let key = hash & KEY_MASK;

        let first = bucket.entries[0].read();
        let entry = if first.key == key {
            first
        } else {
            let second = bucket.entries[1].read();
            if second.key == key {
                second
            } else {
                return TTProbe { cutoff: None, best_move: Move::NULL, hit: None };
            }
        };

        let best_move = entry.best_move;
        let score = score_from_tt(entry.score as i32, ply);
        let eval = (entry.eval != NO_EVAL).then_some(entry.eval as i32);
        let hit = Some(TTHit { score, bound: entry.bound(), depth: entry.depth as i32, eval });

        if (entry.depth as i32) < depth {
            return TTProbe { cutoff: None, best_move, hit };
        }

        let usable = match entry.bound() {
            Bound::Exact => Some(score),
            Bound::Lower if score >= beta => Some(score),
            Bound::Upper if score <= alpha => Some(score),
            _ => None,
        };

        TTProbe { cutoff: usable, best_move, hit }
    }
}

impl Bucket {
    fn empty() -> Self {
        let entry = || TTEntry {
            key_eval_xor_data: AtomicU64::new(EMPTY_KEY_EVAL ^ EMPTY_DATA),
            data: AtomicU64::new(EMPTY_DATA),
        };
        Self { entries: [entry(), entry()] }
    }
}

impl TTEntry {
    #[inline(always)]
    fn read(&self) -> EntryData {
        let data = self.data.load(Ordering::Relaxed);
        let key_eval = self.key_eval_xor_data.load(Ordering::Relaxed) ^ data;
        EntryData::unpack(key_eval, data)
    }

    #[inline(always)]
    fn write(&self, data: u64, key_eval: u64) {
        self.key_eval_xor_data.store(key_eval ^ data, Ordering::Relaxed);
        self.data.store(data, Ordering::Relaxed);
    }
}

impl EntryData {
    #[inline(always)]
    fn pack(&self) -> u64 {
        self.best_move.0 as u64
            | (self.score as u16 as u64) << 32
            | (self.depth as u8 as u64) << 48
            | (self.gen_bound as u64) << 56
    }

    #[inline(always)]
    fn unpack(key_eval: u64, data: u64) -> Self {
        Self {
            key: key_eval & KEY_MASK,
            best_move: Move(data as u32),
            score: (data >> 32) as u16 as i16,
            eval: key_eval as u16 as i16,
            depth: (data >> 48) as u8 as i8,
            gen_bound: (data >> 56) as u8,
        }
    }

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
