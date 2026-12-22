//! Attack tables. Knights, kings and pawns use tables built at compile time.
//! Sliding pieces use magic bitboards, with the magics searched for at startup
//! from a fixed seed, so every run gets the same tables.

use crate::bitboard::Bitboard;
use crate::types::{Color, Square};
use crate::zobrist::split_mix;
use std::sync::LazyLock;

type Step = (i8, i8);

const ROOK_STEPS: [Step; 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
const BISHOP_STEPS: [Step; 4] = [(1, 1), (-1, -1), (1, -1), (-1, 1)];
const KNIGHT_STEPS: [Step; 8] = [
    (1, 2),
    (2, 1),
    (2, -1),
    (1, -2),
    (-1, -2),
    (-2, -1),
    (-2, 1),
    (-1, 2),
];
const KING_STEPS: [Step; 8] = [
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
    (0, -1),
    (1, -1),
];

/// One (file, rank) step from square index `sq`, or None if it leaves the board.
const fn step(sq: usize, (df, dr): Step) -> Option<usize> {
    let f = (sq % 8) as i8 + df;
    let r = (sq / 8) as i8 + dr;
    if f >= 0 && f < 8 && r >= 0 && r < 8 {
        Some((r * 8 + f) as usize)
    } else {
        None
    }
}

const fn leaper_table(steps: &[Step]) -> [Bitboard; 64] {
    let mut table = [Bitboard::EMPTY; 64];
    let mut sq = 0;
    while sq < 64 {
        let mut i = 0;
        while i < steps.len() {
            if let Some(to) = step(sq, steps[i]) {
                table[sq].0 |= 1 << to;
            }
            i += 1;
        }
        sq += 1;
    }
    table
}

static KNIGHT: [Bitboard; 64] = leaper_table(&KNIGHT_STEPS);
static KING: [Bitboard; 64] = leaper_table(&KING_STEPS);
static PAWN: [[Bitboard; 64]; 2] = [
    leaper_table(&[(-1, 1), (1, 1)]),
    leaper_table(&[(-1, -1), (1, -1)]),
];

struct Lines {
    between: [[Bitboard; 64]; 64],
    line: [[Bitboard; 64]; 64],
}

static LINES: Lines = {
    let mut t = Lines {
        between: [[Bitboard::EMPTY; 64]; 64],
        line: [[Bitboard::EMPTY; 64]; 64],
    };
    let mut a = 0;
    while a < 64 {
        let mut d = 0;
        while d < 8 {
            let dir = KING_STEPS[d];
            // Every square on the line through `a` in this direction, both ways.
            let mut full = 1u64 << a;
            let mut cur = a;
            while let Some(n) = step(cur, dir) {
                full |= 1 << n;
                cur = n;
            }
            cur = a;
            while let Some(n) = step(cur, (-dir.0, -dir.1)) {
                full |= 1 << n;
                cur = n;
            }
            let mut passed = 0u64;
            cur = a;
            while let Some(b) = step(cur, dir) {
                t.between[a][b] = Bitboard(passed);
                t.line[a][b] = Bitboard(full);
                passed |= 1 << b;
                cur = b;
            }
            d += 1;
        }
        a += 1;
    }
    t
};

/// Squares strictly between two aligned squares, empty if they are not aligned.
#[inline(always)]
pub fn between(a: Square, b: Square) -> Bitboard {
    LINES.between[a.index()][b.index()]
}

/// The whole rank, file or diagonal through two squares, empty if not aligned.
#[inline(always)]
pub fn line(a: Square, b: Square) -> Bitboard {
    LINES.line[a.index()][b.index()]
}

#[inline(always)]
pub fn knight(sq: Square) -> Bitboard {
    KNIGHT[sq.index()]
}

#[inline(always)]
pub fn king(sq: Square) -> Bitboard {
    KING[sq.index()]
}

/// Squares attacked by a pawn of `color` standing on `sq`.
#[inline(always)]
pub fn pawn(color: Color, sq: Square) -> Bitboard {
    PAWN[color.index()][sq.index()]
}

#[derive(Clone, Copy)]
struct Magic {
    mask: u64,
    factor: u64,
    shift: u32,
    offset: u32,
}

impl Magic {
    #[inline(always)]
    fn slot(&self, occupied: u64) -> usize {
        ((occupied & self.mask).wrapping_mul(self.factor) >> self.shift) as usize
    }
}

struct Sliders {
    rook: [Magic; 64],
    bishop: [Magic; 64],
    table: Vec<Bitboard>,
}

static SLIDERS: LazyLock<Sliders> = LazyLock::new(|| {
    let mut table = Vec::new();
    let mut rng = 0x5eed_0000_a991_c000;
    let mut build =
        |steps: &[Step; 4]| std::array::from_fn(|sq| find_magic(sq, steps, &mut table, &mut rng));
    let rook = build(&ROOK_STEPS);
    let bishop = build(&BISHOP_STEPS);
    Sliders {
        rook,
        bishop,
        table,
    }
});

/// Slider attacks found by walking each ray until it hits a piece.
fn walk(sq: usize, occupied: u64, steps: &[Step; 4]) -> u64 {
    let mut attacks = 0;
    for &dir in steps {
        let mut cur = sq;
        while let Some(next) = step(cur, dir) {
            attacks |= 1 << next;
            if occupied >> next & 1 != 0 {
                break;
            }
            cur = next;
        }
    }
    attacks
}

/// The squares whose occupancy affects a slider on `sq`. The last square of
/// each ray is left out, since a piece there blocks nothing further.
fn relevant_squares(sq: usize, steps: &[Step; 4]) -> u64 {
    let mut mask = 0;
    for &dir in steps {
        let mut cur = sq;
        while let Some(next) = step(cur, dir) {
            if step(next, dir).is_some() {
                mask |= 1 << next;
            }
            cur = next;
        }
    }
    mask
}

/// Tries random sparse factors until one maps every occupancy to a slot without
/// a harmful collision, then appends the finished attack table to `table`.
fn find_magic(sq: usize, steps: &[Step; 4], table: &mut Vec<Bitboard>, rng: &mut u64) -> Magic {
    let mask = relevant_squares(sq, steps);
    let size = 1usize << mask.count_ones();

    // Enumerate every subset of the mask.
    let mut cases = Vec::with_capacity(size);
    let mut subset = 0u64;
    loop {
        cases.push((subset, walk(sq, subset, steps)));
        subset = subset.wrapping_sub(mask) & mask;
        if subset == 0 {
            break;
        }
    }

    let mut next = || {
        let (state, value) = split_mix(*rng);
        *rng = state;
        value
    };
    // Each slot holds the attempt that last wrote it, so a failed attempt does not
    // have to clear the table.
    let mut slots = vec![(0u32, 0u64); size];
    for attempt in 1.. {
        let magic = Magic {
            mask,
            factor: next() & next() & next(),
            shift: 64 - mask.count_ones(),
            offset: table.len() as u32,
        };
        let works = cases.iter().all(|&(occupied, attacks)| {
            let slot = &mut slots[magic.slot(occupied)];
            let free = slot.0 != attempt || slot.1 == attacks;
            *slot = (attempt, attacks);
            free
        });
        if works {
            // Slots no occupancy maps to are never read.
            table.extend(slots.iter().map(|s| Bitboard(s.1)));
            return magic;
        }
    }
    unreachable!("the search only ends by finding a magic")
}

#[inline(always)]
pub fn rook(sq: Square, occupied: Bitboard) -> Bitboard {
    let s = &*SLIDERS;
    let m = &s.rook[sq.index()];
    s.table[m.offset as usize + m.slot(occupied.0)]
}

#[inline(always)]
pub fn bishop(sq: Square, occupied: Bitboard) -> Bitboard {
    let s = &*SLIDERS;
    let m = &s.bishop[sq.index()];
    s.table[m.offset as usize + m.slot(occupied.0)]
}

#[inline(always)]
pub fn queen(sq: Square, occupied: Bitboard) -> Bitboard {
    rook(sq, occupied) | bishop(sq, occupied)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slider_lookups_match_ray_walking() {
        let mut rng = 1;
        for round in 0..2_000 {
            let (state, a) = split_mix(rng);
            let (state, b) = split_mix(state);
            rng = state;
            // Mix dense and sparse boards.
            let occupied = if round % 2 == 0 { a } else { a & b };
            for sq in 0..64 {
                let s = Square::new(sq as u8);
                let occ = Bitboard(occupied);
                assert_eq!(rook(s, occ).0, walk(sq, occupied, &ROOK_STEPS));
                assert_eq!(bishop(s, occ).0, walk(sq, occupied, &BISHOP_STEPS));
            }
        }
    }

    #[test]
    fn leapers_do_not_wrap_around_the_board() {
        let sq = |s: &str| Square::parse(s).unwrap();
        let set = |names: &[&str]| {
            names
                .iter()
                .fold(Bitboard::EMPTY, |b, s| b | Bitboard::from_square(sq(s)))
        };
        assert_eq!(knight(sq("a1")), set(&["b3", "c2"]));
        assert_eq!(knight(sq("h8")), set(&["g6", "f7"]));
        assert_eq!(king(sq("h4")), set(&["g3", "g4", "g5", "h3", "h5"]));
        assert_eq!(pawn(Color::White, sq("a2")), set(&["b3"]));
        assert_eq!(pawn(Color::Black, sq("h7")), set(&["g6"]));
    }

    #[test]
    fn between_and_line() {
        let sq = |s: &str| Square::parse(s).unwrap();
        assert_eq!(between(sq("a1"), sq("d4")).count(), 2);
        assert!(between(sq("a1"), sq("b2")).is_empty());
        assert!(between(sq("a1"), sq("b3")).is_empty());
        assert_eq!(line(sq("c1"), sq("e1")), Bitboard::rank(0));
        assert_eq!(line(sq("a1"), sq("d4")).count(), 8);
        assert!(line(sq("a1"), sq("b3")).is_empty());
    }
}
