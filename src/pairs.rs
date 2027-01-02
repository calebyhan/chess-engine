//! Pairs of pieces where one attacks or defends the other, as inputs for the
//! network. Kings are left out on both sides of a pair. Two pawns on the same or on
//! neighbouring files are a pair too, even if neither attacks the other.
//!
//! Each side numbers the pairs as it sees the board, its own pieces first and mirrored
//! when its king is on files e to h. The trainer in `trainer/src/inputs.rs` must number
//! them the same way.

use crate::bitboard::Bitboard;
use crate::network::fetch_pair;
use crate::position::Board;
use crate::types::Square;

const KINDS: usize = 5;

/// Whether a pair of these kinds is an input. A bishop or rook that attacks a queen is
/// attacked by it too, and so is a pawn that attacks a bishop or queen, so these
/// pairs would only repeat others.
const USED: [[bool; KINDS]; KINDS] = [
    [true, true, false, true, false],
    [true; KINDS],
    [true, true, true, true, false],
    [true, true, true, true, false],
    [true; KINDS],
];

struct Numbers {
    /// The first pair of two kinds, by whether the attacker is an enemy, its kind,
    /// whether the victim is an enemy, and its kind.
    block: [[[[u32; KINDS]; 2]; KINDS]; 2],
    /// Where an attacker on a square starts within a block, by whether it is an enemy and
    /// its kind.
    place: [[[u16; 64]; KINDS]; 2],
    /// The same for two pieces of one kind and side, where the attacker is the lower one.
    /// Less the targets below it, which are not counted.
    half: [[i16; 64]; KINDS],
    count: usize,
}

/// Squares that a piece attacks on an empty board. No pawn stands on the first or
/// last rank, so it attacks nothing from there.
const REACH: [[[u64; 64]; KINDS]; 2] = {
    let mut reach = [[[0; 64]; KINDS]; 2];
    let mut sq = 0usize;
    while sq < 64 {
        let mut to = 0usize;
        while to < 64 {
            let df = (to % 8) as i32 - (sq % 8) as i32;
            let dr = (to / 8) as i32 - (sq / 8) as i32;
            let (af, ar) = (df.abs(), dr.abs());
            let straight = (af == 0) != (ar == 0);
            let diagonal = af == ar && af != 0;
            let pawn = af == 1 && sq >= 8 && sq < 56;
            let hits = [
                [pawn && dr == 1, pawn && dr == -1],
                [af * ar == 2; 2],
                [diagonal; 2],
                [straight; 2],
                [straight || diagonal; 2],
            ];
            let mut kind = 0;
            while kind < KINDS {
                reach[0][kind][sq] |= (hits[kind][0] as u64) << to;
                reach[1][kind][sq] |= (hits[kind][1] as u64) << to;
                kind += 1;
            }
            to += 1;
        }
        sq += 1;
    }
    reach
};

const NUMBERS: Numbers = {
    let mut n = Numbers {
        block: [[[[0; KINDS]; 2]; KINDS]; 2],
        place: [[[0; 64]; KINDS]; 2],
        half: [[0; 64]; KINDS],
        count: 0,
    };
    // Targets of each kind, and those above it.
    let mut all = [0; KINDS];
    let mut above = [0; KINDS];
    let mut i = 0;
    while i < KINDS * 64 {
        let (kind, sq) = (i / 64, i % 64);
        let below = (REACH[0][kind][sq] & ((1 << sq) - 1)).count_ones();
        n.place[0][kind][sq] = all[kind] as u16;
        // As many as for the other side's pawn on the square turned around.
        n.place[1][kind][sq] = n.place[0][kind][sq];
        if kind == 0 && sq >= 8 {
            n.place[1][kind][sq] =
                n.place[1][kind][sq - 1] + REACH[1][kind][sq - 1].count_ones() as u16;
        }
        n.half[kind][sq] = above[kind] as i16 - below as i16;
        all[kind] += REACH[0][kind][sq].count_ones() as usize;
        above[kind] += (REACH[0][kind][sq].count_ones() - below) as usize;
        i += 1;
    }
    let mut i = 0;
    while i < 4 * KINDS * KINDS {
        let (enemy, kind) = (i / (2 * KINDS * KINDS), i / (2 * KINDS) % KINDS);
        let (other, victim) = (i / KINDS % 2, i % KINDS);
        n.block[enemy][kind][other][victim] = n.count as u32;
        if USED[kind][victim] {
            n.count += if kind != victim || kind == 0 && enemy == other {
                all[kind]
            } else if enemy == other {
                above[kind]
            } else if enemy == 0 {
                all[kind]
            } else {
                // The own piece is the attacker.
                0
            };
        }
        i += 1;
    }
    n
};

/// An attacker on a square: what it attacks on an empty board, and the number of
/// its first pair within a block.
#[derive(Clone, Copy)]
#[repr(align(16))]
struct Attacker {
    reach: u64,
    place: i32,
    /// For two pieces of one kind and side.
    half: i32,
}

/// The same numbers, by kind plus 8 for an enemy.
static ATTACKERS: [[Attacker; 64]; 16] = {
    let mut table = [[Attacker {
        reach: 0,
        place: 0,
        half: 0,
    }; 64]; 16];
    let mut i = 0;
    while i < 2 * KINDS * 64 {
        let (enemy, kind, sq) = (i / (KINDS * 64), i / 64 % KINDS, i % 64);
        table[8 * enemy + kind][sq] = Attacker {
            reach: REACH[enemy][kind][sq],
            place: NUMBERS.place[enemy][kind][sq] as i32,
            half: NUMBERS.half[kind][sq] as i32,
        };
        i += 1;
    }
    table
};
static BLOCKS: [[u32; 16]; 16] = {
    let mut table = [[0; 16]; 16];
    let mut i = 0;
    while i < 4 * KINDS * KINDS {
        let (enemy, kind) = (i / (2 * KINDS * KINDS), i / (2 * KINDS) % KINDS);
        let (other, victim) = (i / KINDS % 2, i % KINDS);
        table[8 * enemy + kind][8 * other + victim] = NUMBERS.block[enemy][kind][other][victim];
        i += 1;
    }
    table
};

/// The pairs of attackers come first, then those of pawns.
pub const PAIRS: usize = NUMBERS.count + PAWNS_NUMBERED.1;

/// Squares where a pawn makes a pair with one on a square, by whether they are of
/// different sides, for a pawn that goes up the board. Those that attack each other or of
/// which one protects the other are pairs already.
const fn pawn_partners(sq: usize, enemy: bool) -> u64 {
    let mut set = 0;
    let mut to = 8;
    while to < 56 {
        let df = (to % 8) as i32 - (sq % 8) as i32;
        let dr = (to / 8) as i32 - (sq / 8) as i32;
        let attack = df.abs() == 1 && (dr == 1 || dr == -1 && !enemy);
        if sq != to && df.abs() <= 1 && !attack {
            set |= 1 << to;
        }
        to += 1;
    }
    set
}

/// What `pawn_partners` gives, by side, side of the partner and square.
static PAWN_PARTNERS: [[[u64; 64]; 2]; 2] = {
    let mut table = [[[0; 64]; 2]; 2];
    let mut sq = 8;
    while sq < 56 {
        let same = pawn_partners(sq, false);
        table[0][0][sq] = same;
        table[1][1][sq] = same;
        table[0][1][sq] = pawn_partners(sq, true);
        // The other side goes down the board.
        table[1][0][sq] = pawn_partners(sq ^ 56, true).swap_bytes();
        sq += 1;
    }
    table
};

/// The number of each pair of pawns, and how many there are. A pawn is its square, plus
/// 64 for an enemy.
const PAWNS_NUMBERED: ([[u16; 128]; 128], usize) = {
    let mut numbers = [[0; 128]; 128];
    let mut count = 0;
    let mut a = 8;
    while a < 128 {
        let mut b = a + 1;
        while b < 128 {
            // The lower number is the own pawn if the sides differ.
            let (sq, to, enemy) = (a % 64, b % 64, a < 64 && b >= 64);
            if sq >= 8 && sq < 56 && pawn_partners(sq, enemy) >> to & 1 != 0 {
                numbers[a][b] = count as u16;
                numbers[b][a] = count as u16;
                count += 1;
            }
            b += 1;
        }
        a += 1;
    }
    (numbers, count)
};
static PAWN_NUMBERS: [[u16; 128]; 128] = PAWNS_NUMBERED.0;

/// The pawns of each side.
#[cfg(target_feature = "avx2")]
#[inline(always)]
fn pawns(board: &Board) -> [u64; 2] {
    use std::arch::x86_64::*;
    [0, 8].map(|code| {
        // SAFETY: the build has AVX2, and boards hold 64 aligned bytes.
        let [a, b] = [0, 1].map(|half| unsafe {
            let codes = _mm256_load_si256(board.0.as_ptr().cast::<__m256i>().add(half));
            _mm256_movemask_epi8(_mm256_cmpeq_epi8(codes, _mm256_set1_epi8(code))) as u32
        });
        u64::from(a) | u64::from(b) << 32
    })
}

/// The pawns of each side.
#[cfg(not(target_feature = "avx2"))]
fn pawns(board: &Board) -> [u64; 2] {
    let mut sets = [0; 2];
    for (sq, &code) in board.0.iter().enumerate() {
        if code == 0 || code == 8 {
            sets[usize::from(code / 8)] |= 1 << sq;
        }
    }
    sets
}

/// Adds the pairs of a pawn of `side` on `sq` with `others`.
#[inline(always)]
fn pawn_pairs(side: usize, sq: usize, others: &[u64; 2], list: &mut Vec<Pair>, flips: [usize; 2]) {
    for (other, &set) in others.iter().enumerate() {
        for to in places(set & PAWN_PARTNERS[side][other][sq]) {
            list.push([0, 1].map(|view| {
                let see = |side: usize, sq: usize| (side ^ view) * 64 + ((sq ^ flips[view]) & 63);
                let place = PAWN_NUMBERS[see(side, sq) & 127][see(other, to) & 127];
                let pair = NUMBERS.count as u32 + u32::from(place);
                fetch_pair(pair);
                pair
            }));
        }
    }
}

/// One pair, numbered for White and for Black.
pub type Pair = [u32; 2];

/// What stands on a square, as in `Board`, and the square.
type Piece = (u8, usize);

/// Two pieces of one kind attack each other or neither does, except for pawns of one
/// side. They count once, with the own or the lower one as the attacker.
#[inline(always)]
fn mutual(a: u8, b: u8) -> bool {
    (a ^ b) & 7 == 0 && (a & 7 != 0 || a != b)
}

/// The pair of `attacker` and `victim`. `flips` is what White and Black each change in
/// a square's number to see the board their way.
#[inline(always)]
fn number(attacker: Piece, victim: Piece, flips: [usize; 2]) -> Pair {
    let mutual = mutual(attacker.0, victim.0);
    [0, 1].map(|side| {
        let see = |(code, sq): Piece| {
            let code = usize::from(code) ^ (side * 8);
            (code & 15, (sq ^ flips[side]) & 63)
        };
        let (mut a, mut b) = (see(attacker), see(victim));
        if mutual && b < a {
            (a, b) = (b, a);
        }
        let from = &ATTACKERS[a.0][a.1];
        let before = (from.reach & ((1 << b.1) - 1)).count_ones();
        let place = if mutual && a.0 == b.0 {
            from.half
        } else {
            from.place
        };
        let pair = BLOCKS[a.0][b.0] + place as u32 + before;
        fetch_pair(pair);
        pair
    })
}

/// The squares around each square: along every direction the nearest seven, and one
/// that is a knight's move away. Directions follow each other so that opposite ones are
/// four apart. Squares off the board are 0 and not in `ON_BOARD`.
#[repr(align(64))]
struct Around([u8; 64]);

const DIRECTIONS: [[i32; 4]; 8] = [
    // File and rank of a step, then of the knight's move.
    [0, 1, 1, 2],
    [1, 1, 2, 1],
    [1, 0, 2, -1],
    [1, -1, 1, -2],
    [0, -1, -1, -2],
    [-1, -1, -2, -1],
    [-1, 0, -2, 1],
    [-1, 1, -1, 2],
];

const AROUND: ([Around; 64], [u64; 64]) = {
    let mut around = [const { Around([0; 64]) }; 64];
    let mut on_board = [0; 64];
    let mut i = 0;
    while i < 64 * 64 {
        let (sq, place) = (i / 64, i % 64);
        let [df, dr, kf, kr] = DIRECTIONS[place / 8];
        let steps = place as i32 % 8 + 1;
        let (f, r) = if steps == 8 {
            (kf, kr)
        } else {
            (df * steps, dr * steps)
        };
        let (f, r) = (sq as i32 % 8 + f, sq as i32 / 8 + r);
        if 0 <= f && f < 8 && 0 <= r && r < 8 {
            around[sq].0[place] = (8 * r + f) as u8;
            on_board[sq] |= 1 << place;
        }
        i += 1;
    }
    (around, on_board)
};
static SQUARES: [Around; 64] = AROUND.0;
static ON_BOARD: [u64; 64] = AROUND.1;

/// The places around a square that are a knight's move away.
const KNIGHTS: u64 = 0x8080_8080_8080_8080;
const STRAIGHT: u64 = 0x007f_007f_007f_007f;
const DIAGONAL: u64 = STRAIGHT << 8;
/// The neighbours a pawn of each side attacks.
const PAWNS: [u64; 2] = [1 << 8 | 1 << 56, 1 << 24 | 1 << 40];

/// Places a piece attacks if nothing is in the way, by what it is.
const REACHED: [u64; 16] = {
    let mut reached = [0; 16];
    let mut color = 0;
    while color < 2 {
        reached[8 * color] = PAWNS[color];
        reached[8 * color + 1] = KNIGHTS;
        reached[8 * color + 2] = DIAGONAL;
        reached[8 * color + 3] = STRAIGHT;
        reached[8 * color + 4] = STRAIGHT | DIAGONAL;
        color += 1;
    }
    reached
};

/// For each place a bit for every way to attack the middle from there, and for each
/// piece the ways it can.
const WAYS: [u8; 64] = {
    let mut ways = [0; 64];
    let mut place = 0;
    while place < 64 {
        // A pawn attacks the middle from where one of the other side there would attack.
        let sets = [PAWNS[1], KNIGHTS, DIAGONAL, STRAIGHT, PAWNS[0]];
        let mut way = 0;
        while way < 5 {
            ways[place] |= ((sets[way] >> place & 1) as u8) << way;
            way += 1;
        }
        place += 1;
    }
    ways
};
const CAN: [u8; 16] = [1, 2, 4, 8, 12, 0, 0, 0, 16, 2, 4, 8, 12, 0, 0, 0];

/// Tables of bytes for what stands on a square, by the piece in the middle.
#[repr(align(16))]
struct Kinds([u8; 16]);

/// Not zero for what makes a pair as a victim of the piece in the middle.
static VICTIMS: [Kinds; 16] = {
    let mut table = [const { Kinds([0; 16]) }; 16];
    let mut i = 0;
    while i < 4 * KINDS * KINDS {
        let (own, other) = (
            i / KINDS % 2 * 8 + i % KINDS,
            i / (2 * KINDS * KINDS) * 8 + i / (2 * KINDS) % KINDS,
        );
        if USED[own % 8][other % 8] {
            table[own].0[other] = 0xff;
        }
        i += 1;
    }
    table
};

/// What a piece can, as in `CAN`, if it makes a pair as an attacker of the one in the
/// middle that is not one of `VICTIMS` already.
static ATTACKS: [Kinds; 16] = {
    let mut table = [const { Kinds([0; 16]) }; 16];
    let mut i = 0;
    while i < 4 * KINDS * KINDS {
        let (own, other) = (
            i / KINDS % 2 * 8 + i % KINDS,
            i / (2 * KINDS * KINDS) * 8 + i / (2 * KINDS) % KINDS,
        );
        let mutual = own % 8 == other % 8 && (own % 8 != 0 || own != other);
        if USED[other % 8][own % 8] && !mutual {
            table[own].0[other] = CAN[other];
        }
        i += 1;
    }
    table
};
/// Pieces that attack along lines, and all but kings.
static SLIDERS: Kinds = Kinds([0, 0, 4, 8, 12, 0, 0, 0, 0, 0, 4, 8, 12, 0, 0, 0]);
static ALL: Kinds = Kinds([
    255, 255, 255, 255, 255, 0, 0, 0, 255, 255, 255, 255, 255, 0, 0, 0,
]);

/// What stands around a square.
#[cfg(target_feature = "avx2")]
#[derive(Clone, Copy)]
struct Codes([std::arch::x86_64::__m256i; 2]);

#[cfg(target_feature = "avx2")]
impl Codes {
    #[inline(always)]
    fn new(board: &Board, sq: usize) -> Codes {
        use std::arch::x86_64::*;
        // SAFETY: the build has AVX2, and both arrays hold 64 aligned bytes.
        unsafe {
            let board: *const __m128i = board.0.as_ptr().cast();
            let quarters: [__m256i; 4] =
                std::array::from_fn(|i| _mm256_broadcastsi128_si256(_mm_load_si128(board.add(i))));
            let squares: *const __m256i = SQUARES[sq].0.as_ptr().cast();
            Codes([0, 1].map(|half| {
                let at = _mm256_load_si256(squares.add(half));
                let found = quarters.map(|quarter| _mm256_shuffle_epi8(quarter, at));
                // Bits 4 and 5 of a square's number tell the quarter.
                let (low, high) = (_mm256_slli_epi16::<3>(at), _mm256_slli_epi16::<2>(at));
                let lower = _mm256_blendv_epi8(found[0], found[1], low);
                let upper = _mm256_blendv_epi8(found[2], found[3], low);
                _mm256_blendv_epi8(lower, upper, high)
            }))
        }
    }

    /// The places with something on them, and some off the board.
    #[inline(always)]
    fn occupied(self) -> u64 {
        use std::arch::x86_64::*;
        // SAFETY: the build has AVX2.
        let [a, b] = self.0.map(|codes| unsafe {
            let nothing = _mm256_set1_epi8(Board::NOTHING as i8);
            _mm256_movemask_epi8(_mm256_cmpeq_epi8(codes, nothing)) as u32
        });
        !(u64::from(a) | u64::from(b) << 32)
    }

    /// The places for whose piece `table` has a bit that `ways` has there.
    #[inline(always)]
    fn with(self, table: &Kinds, ways: &[u8; 64]) -> u64 {
        use std::arch::x86_64::*;
        // SAFETY: the build has AVX2, and the arrays have the sizes loaded.
        let [a, b] = [0, 1].map(|half| unsafe {
            let table = _mm256_broadcastsi128_si256(_mm_load_si128(table.0.as_ptr().cast()));
            let ways = _mm256_loadu_si256(ways.as_ptr().cast::<__m256i>().add(half));
            let found = _mm256_and_si256(_mm256_shuffle_epi8(table, self.0[half]), ways);
            _mm256_movemask_epi8(_mm256_cmpeq_epi8(found, _mm256_setzero_si256())) as u32
        });
        !(u64::from(a) | u64::from(b) << 32)
    }
}

/// The same with the vectors of WebAssembly.
#[cfg(target_feature = "simd128")]
#[derive(Clone, Copy)]
struct Codes([std::arch::wasm32::v128; 4]);

#[cfg(target_feature = "simd128")]
impl Codes {
    #[inline(always)]
    fn new(board: &Board, sq: usize) -> Codes {
        use std::arch::wasm32::*;
        // SAFETY: both arrays hold 64 bytes. Loads need no alignment.
        unsafe {
            let board: *const v128 = board.0.as_ptr().cast();
            let quarters: [v128; 4] = std::array::from_fn(|i| v128_load(board.add(i)));
            let squares: *const v128 = SQUARES[sq].0.as_ptr().cast();
            Codes(std::array::from_fn(|part| {
                let at = v128_load(squares.add(part));
                // Numbers from 16 on give 0.
                let found = |i: u8| {
                    let at = u8x16_sub(at, u8x16_splat(16 * i));
                    i8x16_swizzle(quarters[usize::from(i)], at)
                };
                v128_or(v128_or(found(0), found(1)), v128_or(found(2), found(3)))
            }))
        }
    }

    #[inline(always)]
    fn places(sets: [std::arch::wasm32::v128; 4]) -> u64 {
        let bits = sets.map(|set| u64::from(std::arch::wasm32::i8x16_bitmask(set)));
        bits[0] | bits[1] << 16 | bits[2] << 32 | bits[3] << 48
    }

    #[inline(always)]
    fn occupied(self) -> u64 {
        use std::arch::wasm32::*;
        Codes::places(
            self.0
                .map(|codes| i8x16_ne(codes, u8x16_splat(Board::NOTHING))),
        )
    }

    #[inline(always)]
    fn with(self, table: &Kinds, ways: &[u8; 64]) -> u64 {
        use std::arch::wasm32::*;
        // SAFETY: the arrays have the sizes loaded. Loads need no alignment.
        Codes::places(std::array::from_fn(|part| unsafe {
            let table = v128_load(table.0.as_ptr().cast());
            let ways = v128_load(ways.as_ptr().cast::<v128>().add(part));
            let found = v128_and(i8x16_swizzle(table, self.0[part]), ways);
            i8x16_ne(found, u8x16_splat(0))
        }))
    }
}

/// The same without vectors.
#[cfg(not(any(target_feature = "avx2", target_feature = "simd128")))]
#[derive(Clone, Copy)]
struct Codes([u8; 64]);

#[cfg(not(any(target_feature = "avx2", target_feature = "simd128")))]
impl Codes {
    #[inline(always)]
    fn new(board: &Board, sq: usize) -> Codes {
        Codes(SQUARES[sq].0.map(|at| board.0[usize::from(at & 63)]))
    }

    #[inline(always)]
    fn places(self, is: impl Fn(usize, u8) -> bool) -> u64 {
        let mut set = 0;
        for (place, &code) in self.0.iter().enumerate() {
            set |= u64::from(is(place, code)) << place;
        }
        set
    }

    #[inline(always)]
    fn occupied(self) -> u64 {
        self.places(|_, code| code != Board::NOTHING)
    }

    #[inline(always)]
    fn with(self, table: &Kinds, ways: &[u8; 64]) -> u64 {
        self.places(|place, code| table.0[usize::from(code & 15)] & ways[place] != 0)
    }
}

static EVERYWHERE: [u8; 64] = [0xff; 64];
static WAYS_TABLE: [u8; 64] = WAYS;
static REACHED_TABLE: [u64; 16] = REACHED;

/// The nearest pieces around a square.
struct Near {
    sq: usize,
    codes: Codes,
    /// Their places. On each line only the nearest.
    places: u64,
}

impl Near {
    #[inline(always)]
    fn new(board: &Board, sq: usize) -> Near {
        let codes = Codes::new(board, sq);
        let occupied = codes.occupied() & ON_BOARD[sq];
        // The knight's place is the highest of each direction, so setting it stops the
        // search for the lowest.
        let stop = occupied | KNIGHTS;
        let lowest = stop & !(stop - 0x0101_0101_0101_0101);
        Near {
            sq,
            codes,
            places: lowest & !KNIGHTS | occupied & KNIGHTS,
        }
    }

    #[inline(always)]
    fn piece(&self, board: &Board, place: usize) -> Piece {
        let sq = usize::from(SQUARES[self.sq].0[place & 63]) & 63;
        (board.0[sq], sq)
    }

    /// Adds the pairs in which `own`, on this square, is the attacker. With `once` a
    /// mutual pair counts only from the lower square.
    #[inline(always)]
    fn victims(&self, board: &Board, own: u8, list: &mut Vec<Pair>, flips: [usize; 2], once: bool) {
        let own = own & 15;
        let victims = self.places
            & REACHED_TABLE[usize::from(own)]
            & self.codes.with(&VICTIMS[usize::from(own)], &EVERYWHERE);
        for place in places(victims) {
            let victim = self.piece(board, place);
            if !once || !mutual(own, victim.0) || self.sq < victim.1 {
                list.push(number((own, self.sq), victim, flips));
            }
        }
    }

    /// Adds all pairs that `own`, on this square, is part of.
    #[inline(always)]
    fn own_pairs(&self, board: &Board, own: u8, list: &mut Vec<Pair>, flips: [usize; 2]) {
        self.victims(board, own, list, flips, false);
        let own = own & 15;
        let attackers = self.places & self.codes.with(&ATTACKS[usize::from(own)], &WAYS_TABLE);
        for place in places(attackers) {
            list.push(number(self.piece(board, place), (own, self.sq), flips));
        }
    }

    /// Adds the pairs that see each other across this square when it is empty.
    #[inline(always)]
    fn pairs_across(&self, board: &Board, list: &mut Vec<Pair>, flips: [usize; 2]) {
        let in_line = self.places & !KNIGHTS;
        let sliders = in_line & self.codes.with(&SLIDERS, &WAYS_TABLE);
        let seen = in_line & self.codes.with(&ALL, &EVERYWHERE);
        // Every place of the directions with a piece that can be seen, then of those
        // opposite to them.
        let directions = ((seen + 0x7f7f_7f7f_7f7f_7f7f) & KNIGHTS) >> 7;
        let opposite = (directions * 0xff).rotate_left(32);
        for place in places(sliders & opposite) {
            let direction = (place / 8 + 4) % 8 * 8;
            let other = direction + (seen >> direction).trailing_zeros() as usize;
            let (attacker, victim) = (self.piece(board, place), self.piece(board, other));
            if USED_CODES[usize::from(attacker.0 & 15)] >> (victim.0 & 15) & 1 != 0
                && (!mutual(attacker.0, victim.0) || attacker.1 < victim.1)
            {
                list.push(number(attacker, victim, flips));
            }
        }
    }
}

/// `USED` as bits, by what the pieces are.
static USED_CODES: [u16; 16] = {
    let mut table = [0; 16];
    let mut i = 0;
    while i < 256 {
        let (a, b) = (i / 16, i % 16);
        if a % 8 < KINDS && b % 8 < KINDS && USED[a % 8][b % 8] {
            table[a] |= 1 << b;
        }
        i += 1;
    }
    table
};

#[inline(always)]
fn places(set: u64) -> impl Iterator<Item = usize> {
    Bitboard(set).map(Square::index)
}

/// Squares where the two boards differ.
#[cfg(target_feature = "avx2")]
#[inline(always)]
pub fn touched(before: &Board, after: &Board) -> Bitboard {
    use std::arch::x86_64::*;
    // SAFETY: the build has AVX2, and boards hold 64 aligned bytes.
    let [a, b] = [0, 1].map(|half| unsafe {
        let [x, y] = [before, after]
            .map(|board| _mm256_load_si256(board.0.as_ptr().cast::<__m256i>().add(half)));
        _mm256_movemask_epi8(_mm256_cmpeq_epi8(x, y)) as u32
    });
    Bitboard(!(u64::from(a) | u64::from(b) << 32))
}

/// Squares where the two boards differ.
#[cfg(not(target_feature = "avx2"))]
pub fn touched(before: &Board, after: &Board) -> Bitboard {
    let mut set = 0;
    for (i, (a, b)) in before.0.iter().zip(&after.0).enumerate() {
        set |= u64::from(a != b) << i;
    }
    Bitboard(set)
}

/// Pairs to turn on and off to get from one position to another.
#[derive(Clone, Default)]
pub struct Changes {
    pub on: Vec<Pair>,
    pub off: Vec<Pair>,
}

impl Changes {
    /// Sets this to every pair on the board, and nothing to turn off.
    pub fn all(&mut self, board: &Board, flips: [usize; 2]) {
        self.on.clear();
        self.off.clear();
        for (sq, &own) in board.0.iter().enumerate() {
            if own & 7 < KINDS as u8 {
                let near = Near::new(board, sq);
                near.victims(board, own, &mut self.on, flips, true);
            }
        }
        let mut rest = pawns(board);
        for side in 0..2 {
            for sq in places(rest[side]) {
                rest[side] &= !(1 << sq);
                pawn_pairs(side, sq, &rest, &mut self.on, flips);
            }
        }
    }

    /// Sets this to the pairs that differ, given the squares that do.
    ///
    /// Takes the pieces off and puts them on one by one. Each time only the nearest pieces
    /// around the square matter: those it attacks, those that attack it, and those that
    /// see each other across it when it is empty. A pair can be turned on and off again on
    /// the way, which cancels out.
    #[inline]
    pub fn find(&mut self, before: &Board, after: &Board, touched: Bitboard, flips: [usize; 2]) {
        self.on.clear();
        self.off.clear();
        let mut board = *before;
        let (mut swapped, mut filled) = (Bitboard::EMPTY, Bitboard::EMPTY);
        for sq in touched {
            let sq = sq.index();
            let (old, new) = (before.0[sq], after.0[sq]);
            if old == Board::NOTHING {
                filled |= Bitboard(1 << sq);
                continue;
            }
            if new != Board::NOTHING {
                swapped |= Bitboard(1 << sq);
                continue;
            }
            let near = Near::new(&board, sq);
            near.own_pairs(&board, old, &mut self.off, flips);
            near.pairs_across(&board, &mut self.on, flips);
            board.0[sq] = new;
        }
        for sq in swapped {
            let sq = sq.index();
            let near = Near::new(&board, sq);
            near.own_pairs(&board, before.0[sq], &mut self.off, flips);
            near.own_pairs(&board, after.0[sq], &mut self.on, flips);
            board.0[sq] = after.0[sq];
        }
        for sq in filled {
            let sq = sq.index();
            let near = Near::new(&board, sq);
            near.own_pairs(&board, after.0[sq], &mut self.on, flips);
            near.pairs_across(&board, &mut self.off, flips);
            board.0[sq] = after.0[sq];
        }
        let (old, new) = (pawns(before), pawns(after));
        let mut there = old;
        for side in 0..2 {
            for sq in places(old[side] & !new[side]) {
                there[side] &= !(1 << sq);
                pawn_pairs(side, sq, &there, &mut self.off, flips);
            }
        }
        for side in 0..2 {
            for sq in places(new[side] & !old[side]) {
                pawn_pairs(side, sq, &there, &mut self.on, flips);
                there[side] |= 1 << sq;
            }
        }
    }
}
