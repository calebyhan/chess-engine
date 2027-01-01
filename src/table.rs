//! The transposition table: results of earlier searches, found by position.

use crate::search::{MATE_BOUND, Memory};
use crate::types::Move;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

pub const DEFAULT_MEGABYTES: usize = 16;

/// What a stored score says about the true one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Bound {
    /// The true score is at most this.
    Upper,
    /// The true score is at least this.
    Lower,
    Exact,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Entry {
    pub best: Option<Move>,
    pub score: i32,
    pub depth: u32,
    pub bound: Bound,
}

/// Two words that threads may write at once without locks. The first holds the
/// hash mixed with the second, so a half-written slot fails to match.
#[derive(Default)]
struct Slot {
    check: AtomicU64,
    data: AtomicU64,
}

// Layout of `data`: move 0-15, score 16-31, depth 32-39, bound 40-41,
// generation 42-47. Bit 48 is set in every used slot.
const USED: u64 = 1 << 48;

pub struct Table {
    slots: Vec<Slot>,
    /// Counts searches, so that results from old ones are replaced first.
    generation: u64,
    /// What earlier searches learned about moves, one for each thread.
    memories: Mutex<Vec<Memory>>,
}

impl Table {
    /// Zero megabytes gives a table that never holds anything.
    pub fn new(megabytes: usize) -> Table {
        let mut slots = Vec::new();
        slots.resize_with(megabytes * (1 << 20) / size_of::<Slot>(), Slot::default);
        Table {
            slots,
            generation: 0,
            memories: Mutex::default(),
        }
    }

    pub fn clear(&mut self) {
        self.slots.fill_with(Slot::default);
        self.generation = 0;
        self.memories = Mutex::default();
    }

    pub fn take_memory(&self) -> Option<Memory> {
        self.memories.lock().ok()?.pop()
    }

    pub fn keep_memory(&self, memory: Memory) {
        if let Ok(mut memories) = self.memories.lock() {
            memories.push(memory);
        }
    }

    pub fn start_search(&mut self) {
        self.generation = (self.generation + 1) & 63;
    }

    /// Spreads the hash evenly over any number of slots.
    #[inline(always)]
    fn slot(&self, hash: u64) -> Option<&Slot> {
        let index = (u128::from(hash) * self.slots.len() as u128) >> 64;
        self.slots.get(index as usize)
    }

    /// Starts loading the slot for `hash`, which will be needed soon. Reading
    /// it from memory takes longer than the work done in the meantime.
    #[inline(always)]
    pub fn prefetch(&self, hash: u64) {
        #[cfg(target_arch = "x86_64")]
        if let Some(slot) = self.slot(hash) {
            use std::arch::x86_64::{_MM_HINT_T0, _mm_prefetch};
            // SAFETY: a prefetch reads nothing into the program.
            unsafe { _mm_prefetch::<_MM_HINT_T0>(std::ptr::from_ref(slot).cast()) };
        }
        #[cfg(not(target_arch = "x86_64"))]
        let _ = hash;
    }

    /// Mate scores are stored as distances from the position itself, and
    /// returned as distances from the root, `ply` plies earlier.
    #[inline]
    pub fn get(&self, hash: u64, ply: usize) -> Option<Entry> {
        let slot = self.slot(hash)?;
        let data = slot.data.load(Ordering::Relaxed);
        if data & USED == 0 || slot.check.load(Ordering::Relaxed) ^ data != hash {
            return None;
        }
        let stored = i32::from((data >> 16) as u16 as i16);
        Some(Entry {
            best: Move::from_bits(data as u16),
            score: if stored >= MATE_BOUND {
                stored - ply as i32
            } else if stored <= -MATE_BOUND {
                stored + ply as i32
            } else {
                stored
            },
            depth: (data >> 32) as u32 & 0xff,
            bound: match data >> 40 & 3 {
                0 => Bound::Upper,
                1 => Bound::Lower,
                _ => Bound::Exact,
            },
        })
    }

    #[inline]
    pub fn put(&self, hash: u64, ply: usize, entry: Entry) {
        let Some(slot) = self.slot(hash) else { return };
        let old = slot.data.load(Ordering::Relaxed);
        let same_position = slot.check.load(Ordering::Relaxed) ^ old == hash;
        let current = old >> 42 & 63 == self.generation;
        let old_depth = (old >> 32) as u32 & 0xff;
        // Keep clearly deeper work from this search. Losing it costs more.
        if old & USED != 0
            && current
            && old_depth > entry.depth + 3
            && (!same_position || entry.bound != Bound::Exact)
        {
            return;
        }
        // Captures alone say less than any search.
        if old & USED != 0 && current && entry.depth == 0 && old_depth > 0 {
            return;
        }
        // Without a new best move, the old one is still the best guess.
        let best = match entry.best {
            Some(m) => m.to_bits(),
            None if same_position => old as u16,
            None => 0,
        };
        let score = if entry.score >= MATE_BOUND {
            entry.score + ply as i32
        } else if entry.score <= -MATE_BOUND {
            entry.score - ply as i32
        } else {
            entry.score
        };
        let data = u64::from(best)
            | u64::from(score as i16 as u16) << 16
            | u64::from(entry.depth.min(255)) << 32
            | (entry.bound as u64) << 40
            | self.generation << 42
            | USED;
        slot.check.store(hash ^ data, Ordering::Relaxed);
        slot.data.store(data, Ordering::Relaxed);
    }

    /// How full the table is with results of this search, in thousandths.
    pub fn permille_used(&self) -> usize {
        let sample = &self.slots[..self.slots.len().min(1000)];
        let used = |s: &&Slot| {
            let data = s.data.load(Ordering::Relaxed);
            data & USED != 0 && data >> 42 & 63 == self.generation
        };
        sample.iter().filter(used).count() * 1000 / sample.len().max(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::MATE;
    use crate::types::Square;

    fn entry(score: i32, depth: u32) -> Entry {
        Entry {
            best: Some(Move::new(Square::E1, Square::G1, Move::CASTLE_KING)),
            score,
            depth,
            bound: Bound::Lower,
        }
    }

    #[test]
    fn returns_what_was_stored() {
        let table = Table::new(1);
        let hash = 0x0123_4567_89ab_cdef;
        assert_eq!(table.get(hash, 0), None);
        for score in [0, -1, 57, -1234, 9000] {
            table.put(hash, 3, entry(score, 7));
            assert_eq!(table.get(hash, 5), Some(entry(score, 7)));
        }
        // Same slot, different position.
        assert_eq!(table.get(hash ^ 1, 0), None);
    }

    #[test]
    fn mate_distances_follow_the_ply() {
        let table = Table::new(1);
        // Mate 10 plies from the root, found at ply 4, is 6 plies away.
        table.put(1, 4, entry(MATE - 10, 1));
        assert_eq!(table.get(1, 0).unwrap().score, MATE - 6);
        table.put(1, 4, entry(10 - MATE, 1));
        assert_eq!(table.get(1, 2).unwrap().score, 8 - MATE);
    }

    #[test]
    fn deep_results_survive_until_the_next_search() {
        let mut table = Table::new(1);
        table.put(1, 0, entry(5, 20));
        table.put(2, 0, entry(6, 1));
        assert_eq!(table.get(1, 0).unwrap().depth, 20);
        table.start_search();
        table.put(2, 0, entry(6, 1));
        assert_eq!(table.get(1, 0), None);
        assert_eq!(table.get(2, 0).unwrap().depth, 1);
    }

    #[test]
    fn a_missing_best_move_keeps_the_old_one() {
        let table = Table::new(1);
        table.put(1, 0, entry(5, 2));
        let without = Entry {
            best: None,
            ..entry(5, 3)
        };
        table.put(1, 0, without);
        assert_eq!(table.get(1, 0), Some(entry(5, 3)));
    }

    #[test]
    fn an_empty_table_holds_nothing() {
        let table = Table::new(0);
        table.put(1, 0, entry(5, 2));
        assert_eq!(table.get(1, 0), None);
        assert_eq!(table.permille_used(), 0);
    }
}
