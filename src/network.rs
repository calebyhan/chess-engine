//! Evaluation by a small neural network.
//!
//! Each side sees the board from its own end as 768 inputs, one per kind of
//! piece, owner and square. A hidden layer of `HIDDEN` values is kept for each
//! side. Its first half is multiplied by its second, and two small layers turn
//! the products of both sides into the score for the side to move. The weights
//! of these layers depend on how many pieces are left.
//!
//! The board is mirrored when a side's own king is on files e to h, so that the
//! king is always on the left. Which weights the inputs have also depends on where
//! that king is.
//!
//! A move changes only a few inputs, so the hidden layers are updated from
//! those of the position before instead of being worked out from nothing. The
//! exception is a king move that changes how its side sees the board. Then they are
//! updated from the last position that this side saw in the same way.

use crate::bitboard::Bitboard;
use crate::pairs::{self, PAIRS, Pair};
use crate::position::{Board, Position};
use crate::types::{Color, Move, PieceType, Square};

const HIDDEN: usize = 768;
/// Inputs for a board, and sets of weights for them.
const INPUTS: usize = 768;
const KING_AREAS: usize = 10;
/// Values in the two small layers.
const SECOND: usize = 16;
const THIRD: usize = 32;
/// Sets of weights for the small layers, each for an equal range of piece counts.
const OUTPUTS: usize = 8;
/// The network's output 1.0 in centipawns.
const SCALE: f32 = 400.0;
/// What 1.0 is stored as in the hidden layer, in the products of its halves, and
/// in the weights of the second layer.
const HIDDEN_ONE: i16 = 255;
const PRODUCT_ONE: f32 = (255 * 255) as f32 / 512.0;
const SECOND_ONE: f32 = 64.0;
/// Turns sums of products times such weights into values.
const SUM_SCALE: f32 = 1.0 / (PRODUCT_ONE * SECOND_ONE);
/// Keeps scores clear of mate scores.
const MAX_SCORE: f32 = 20_000.0;

type Hidden = [i16; HIDDEN];
/// The weights of one attacking pair.
#[repr(align(64))]
struct PairRow([u8; HIDDEN]);
/// The products of both sides, own side first, each up to 127.
#[repr(align(64))]
struct Products([u8; HIDDEN]);
/// For each four products the weights for every output.
type SecondWeights = [[[i8; 4]; SECOND]; HIDDEN / 4];

/// The layout of the file the trainer writes, padded to whole 64 bytes.
#[repr(C, align(64))]
struct Network {
    /// In 8 bits, because there are so many, and in the order `add_pairs` explains.
    pair_weights: [PairRow; PAIRS],
    input_weights: [[Hidden; INPUTS]; KING_AREAS],
    input_bias: Hidden,
    second_weights: [SecondWeights; OUTPUTS],
    second_bias: [[f32; SECOND]; OUTPUTS],
    third_weights: [[[f32; THIRD]; SECOND]; OUTPUTS],
    third_bias: [[f32; THIRD]; OUTPUTS],
    output_weights: [[f32; THIRD]; OUTPUTS],
    output_bias: [f32; OUTPUTS],
}

// SAFETY: any bytes are valid integers and floats, and `transmute` checks the size.
static NETWORK: Network = unsafe { std::mem::transmute(*include_bytes!("../networks/net.bin")) };

/// The hidden layer before its activation, as White and as Black see it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(align(64))]
struct Accumulator([Hidden; 2]);

/// The last hidden layer worked out for a side and a view, and the board it is
/// for. The next position seen that way tends to have most of the same pieces.
#[derive(Clone)]
struct Latest {
    values: Hidden,
    board: Option<Board>,
}

/// One input, numbered for White and for Black.
type Input = [u16; 2];

#[inline(always)]
fn input(code: u8, sq: Square) -> Input {
    let base = 64 * u16::from(code & 7) + sq.index() as u16;
    let other = base + INPUTS as u16 / 2;
    // Black sees the board upside down.
    if code & 8 == 0 {
        [base, other ^ 56]
    } else {
        [other, base ^ 56]
    }
}

/// How a side sees the board.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
struct View {
    /// 7 to mirror the files, otherwise 0.
    mirror: u16,
    /// Which set of weights its inputs have.
    area: u8,
}

impl View {
    const COUNT: usize = 2 * KING_AREAS;

    fn index(self) -> usize {
        usize::from(self.area) * 2 + usize::from(self.mirror != 0)
    }

    /// For the side with its king on `king`.
    #[inline(always)]
    fn new(side: Color, king: Square) -> View {
        let file = king.index() % 8;
        let rank = match side {
            Color::White => king.index() / 8,
            Color::Black => 7 - king.index() / 8,
        };
        let mirror = if file > 3 { 7 } else { 0 };
        let area = match (rank, file ^ mirror) {
            (0, file) => file as u8,
            (1, file) => 4 + file as u8,
            (2 | 3, _) => 8,
            _ => 9,
        };
        View {
            mirror: mirror as u16,
            area,
        }
    }

    #[inline(always)]
    fn weights(self, input: Input, side: usize) -> &'static Hidden {
        &NETWORK.input_weights[usize::from(self.area)][usize::from(input[side] ^ self.mirror)]
    }
}

/// The inputs that differ between two positions.
#[derive(Clone, Default)]
struct Changes {
    on: Vec<Input>,
    off: Vec<Input>,
    pairs: pairs::Changes,
}

impl Changes {
    /// Sets this to everything on `board`, and nothing to turn off.
    fn all(&mut self, board: &Board, flips: [usize; 2]) {
        self.on.clear();
        self.off.clear();
        list_pieces(board, Bitboard::ALL, &mut self.on);
        self.pairs.all(board, flips);
    }

    /// Sets this to what differs, given the squares that do.
    fn find(&mut self, before: &Board, after: &Board, touched: Bitboard, flips: [usize; 2]) {
        self.on.clear();
        self.off.clear();
        list_pieces(before, touched, &mut self.off);
        list_pieces(after, touched, &mut self.on);
        self.pairs.find(before, after, touched, flips);
    }
}

#[inline(always)]
fn list_pieces(board: &Board, squares: Bitboard, list: &mut Vec<Input>) {
    for sq in squares {
        let code = board.0[sq.index()];
        if code != Board::NOTHING {
            list.push(input(code, sq));
        }
    }
}

impl Accumulator {
    const ZERO: Accumulator = Accumulator([[0; HIDDEN]; 2]);

    /// Worked out from nothing but the position.
    fn new(pos: &Position) -> Accumulator {
        let views = views(pos);
        let mut changes = Changes::default();
        changes.all(pos.board(), flips(views));
        let mut acc = Accumulator::ZERO;
        for (side, values) in acc.0.iter_mut().enumerate() {
            update(&NETWORK.input_bias, values, &changes, side, views[side]);
        }
        acc
    }

    /// Centipawns for the side to move in `pos`, which this must belong to.
    fn score(&self, pos: &Position) -> i32 {
        let us = pos.side_to_move().index();
        // From 2 to 32 pieces.
        let bucket = (pos.occupied().count() as usize - 2) / 32usize.div_ceil(OUTPUTS);
        let mut products = Products([0; HIDDEN]);
        let (own, other) = products.0.split_at_mut(HIDDEN / 2);
        multiply_halves(&self.0[us], own);
        multiply_halves(&self.0[us ^ 1], other);
        let sums = second_layer(&products, &NETWORK.second_weights[bucket]);

        let output = small_layers(&sums, bucket);
        (output * SCALE).clamp(-MAX_SCORE, MAX_SCORE) as i32
    }
}

/// Tells for each product of each side whether it is not zero in `pos`.
pub fn used_products(pos: &Position) -> [[bool; PRODUCTS]; 2] {
    Accumulator::new(pos).0.map(|values| {
        let mut products = [0; PRODUCTS];
        multiply_halves(&values, &mut products);
        products.map(|p| p != 0)
    })
}

/// How many products one side has.
pub const PRODUCTS: usize = HIDDEN / 2;

/// The network file with the products in the given order, which changes no score.
/// The network is fastest with those together that are zero together.
pub fn arranged(order: &[usize]) -> Vec<u8> {
    assert_eq!(order.len(), PRODUCTS);
    let mut bytes = Vec::with_capacity(size_of::<Network>());
    for PairRow(row) in &NETWORK.pair_weights {
        let row = pack(&std::array::from_fn(|i| {
            unpack(row)[i / PRODUCTS * PRODUCTS + order[i % PRODUCTS]]
        }));
        bytes.extend_from_slice(&row);
    }
    let weights = NETWORK.input_weights.as_flattened();
    for hidden in weights.iter().chain([&NETWORK.input_bias]) {
        for half in hidden.as_chunks::<PRODUCTS>().0 {
            bytes.extend(order.iter().flat_map(|&i| half[i].to_le_bytes()));
        }
    }
    for weights in &NETWORK.second_weights {
        for four in 0..HIDDEN / 4 {
            #[allow(clippy::needless_range_loop)]
            for output in 0..SECOND {
                bytes.extend((four * 4..four * 4 + 4).map(|i| {
                    let from = i / PRODUCTS * PRODUCTS + order[i % PRODUCTS];
                    weights[from / 4][output][from % 4] as u8
                }));
            }
        }
    }
    let file: &[u8] = include_bytes!("../networks/net.bin");
    bytes.extend_from_slice(&file[bytes.len()..]);
    bytes
}

fn views(pos: &Position) -> [View; 2] {
    [Color::White, Color::Black].map(|side| View::new(side, pos.king(side)))
}

/// What each side changes in a square's number to see the board its way.
fn flips(views: [View; 2]) -> [usize; 2] {
    [0, 56].map(|turn| turn ^ usize::from(views[turn / 56].mirror))
}

/// Puts the weights of a pair in the order they are stored in.
fn pack(weights: &[i8; HIDDEN]) -> [u8; HIDDEN] {
    std::array::from_fn(|i| {
        let weight = weights[i / 32 * 32 + i % 32 / 2 + i % 2 * 16] as u8;
        if i % 2 == 0 { weight ^ 0x80 } else { weight }
    })
}

/// The opposite of `pack`.
fn unpack(row: &[u8; HIDDEN]) -> [i8; HIDDEN] {
    std::array::from_fn(|i| {
        let byte = row[i / 32 * 32 + i % 16 * 2 + i % 32 / 16];
        (if i % 32 < 16 { byte ^ 0x80 } else { byte }) as i8
    })
}

/// Sets `new`, the hidden layer of `side`, to `old` with inputs turned on and off.
///
/// Every 32 weights of a pair are stored so that 16 bits hold number i of the first 16,
/// plus 128, in the lower byte and number i of the last 16 in the upper one. So the sum
/// of the 16-bit values and the sum of their upper bytes give both.
#[cfg(any(test, not(any(target_feature = "avx2", target_feature = "simd128"))))]
fn update_plain(old: &Hidden, new: &mut Hidden, changes: &Changes, side: usize, view: View) {
    *new = *old;
    let row = |pair: &Pair| unpack(&NETWORK.pair_weights[pair[side] as usize].0);
    for (inputs, pairs, sign) in [
        (&changes.on, &changes.pairs.on, 1),
        (&changes.off, &changes.pairs.off, -1),
    ] {
        for &input in inputs {
            for (v, w) in new.iter_mut().zip(view.weights(input, side)) {
                *v += sign * w;
            }
        }
        for pair in pairs {
            for (v, w) in new.iter_mut().zip(row(pair)) {
                *v += sign * i16::from(w);
            }
        }
    }
}

/// Has the start of a pair's weights fetched, as they will be needed soon.
#[inline(always)]
pub(crate) fn fetch_pair(pair: u32) {
    #[cfg(target_arch = "x86_64")]
    {
        use std::arch::x86_64::{_MM_HINT_T0, _mm_prefetch};
        let row = NETWORK.pair_weights[pair as usize].0.as_ptr();
        for start in [0, 64, 128, 192] {
            // SAFETY: a prefetch reads nothing into the program.
            unsafe { _mm_prefetch::<_MM_HINT_T0>(row.wrapping_add(start).cast()) };
        }
    }
    #[cfg(not(target_arch = "x86_64"))]
    let _ = pair;
}

/// The same as `update_plain`, 128 values at a time.
#[cfg(target_feature = "avx2")]
fn update(old: &Hidden, new: &mut Hidden, changes: &Changes, side: usize, view: View) {
    use std::arch::x86_64::*;
    /// Vectors of 32 pair weights worked on at once, as many as fit in the registers.
    const AT_ONCE: usize = 4;
    const { assert!(HIDDEN.is_multiple_of(32 * AT_ONCE)) };
    let row = |pair: &Pair| NETWORK.pair_weights[pair[side] as usize].0.as_ptr();
    let extra = 128 * (changes.pairs.on.len() as i32 - changes.pairs.off.len() as i32);
    // SAFETY: the build has AVX2, and all arrays hold a whole number of vectors. Rows
    // are aligned to 64 bytes, and the other loads and stores do not need alignment.
    unsafe {
        let extra = _mm256_set1_epi16(extra as i16);
        for start in (0..HIDDEN).step_by(32 * AT_ONCE) {
            let mut words = [_mm256_setzero_si256(); AT_ONCE];
            let mut upper = [_mm256_setzero_si256(); AT_ONCE];
            for pair in &changes.pairs.on {
                let row = row(pair).add(start).cast::<__m256i>();
                for i in 0..AT_ONCE {
                    let w = _mm256_load_si256(row.add(i));
                    words[i] = _mm256_add_epi16(words[i], w);
                    upper[i] = _mm256_add_epi16(upper[i], _mm256_srai_epi16::<8>(w));
                }
            }
            for pair in &changes.pairs.off {
                let row = row(pair).add(start).cast::<__m256i>();
                for i in 0..AT_ONCE {
                    let w = _mm256_load_si256(row.add(i));
                    words[i] = _mm256_sub_epi16(words[i], w);
                    upper[i] = _mm256_sub_epi16(upper[i], _mm256_srai_epi16::<8>(w));
                }
            }
            let mut values = [_mm256_setzero_si256(); 2 * AT_ONCE];
            for i in 0..AT_ONCE {
                let lower = _mm256_sub_epi16(words[i], _mm256_slli_epi16::<8>(upper[i]));
                values[2 * i] = _mm256_sub_epi16(lower, extra);
                values[2 * i + 1] = upper[i];
            }
            let load = |from: &Hidden, i| {
                _mm256_loadu_si256(from.as_ptr().add(start).cast::<__m256i>().add(i))
            };
            for (i, v) in values.iter_mut().enumerate() {
                *v = _mm256_add_epi16(*v, load(old, i));
            }
            for &input in &changes.on {
                let weights = view.weights(input, side);
                for (i, v) in values.iter_mut().enumerate() {
                    *v = _mm256_add_epi16(*v, load(weights, i));
                }
            }
            for &input in &changes.off {
                let weights = view.weights(input, side);
                for (i, v) in values.iter_mut().enumerate() {
                    *v = _mm256_sub_epi16(*v, load(weights, i));
                }
            }
            let new = new.as_mut_ptr().add(start).cast::<__m256i>();
            for (i, v) in values.into_iter().enumerate() {
                _mm256_storeu_si256(new.add(i), v);
            }
        }
    }
}

/// The same as `update_plain`, 32 values at a time, for WebAssembly.
#[cfg(target_feature = "simd128")]
fn update(old: &Hidden, new: &mut Hidden, changes: &Changes, side: usize, view: View) {
    use std::arch::wasm32::*;
    const { assert!(HIDDEN.is_multiple_of(32)) };
    let row = |pair: &Pair| NETWORK.pair_weights[pair[side] as usize].0.as_ptr();
    let extra = 128 * (changes.pairs.on.len() as i32 - changes.pairs.off.len() as i32);
    // SAFETY: all arrays hold a whole number of vectors, and loads and stores do not
    // need alignment.
    unsafe {
        let extra = i16x8_splat(extra as i16);
        for start in (0..HIDDEN).step_by(32) {
            let mut words = [i16x8_splat(0); 2];
            let mut upper = [i16x8_splat(0); 2];
            for pair in &changes.pairs.on {
                let row = row(pair).add(start).cast::<v128>();
                for i in 0..2 {
                    let w = v128_load(row.add(i));
                    words[i] = i16x8_add(words[i], w);
                    upper[i] = i16x8_add(upper[i], i16x8_shr(w, 8));
                }
            }
            for pair in &changes.pairs.off {
                let row = row(pair).add(start).cast::<v128>();
                for i in 0..2 {
                    let w = v128_load(row.add(i));
                    words[i] = i16x8_sub(words[i], w);
                    upper[i] = i16x8_sub(upper[i], i16x8_shr(w, 8));
                }
            }
            let lower = |i: usize| i16x8_sub(i16x8_sub(words[i], i16x8_shl(upper[i], 8)), extra);
            let mut values = [lower(0), lower(1), upper[0], upper[1]];
            let load = |from: &Hidden, i| v128_load(from.as_ptr().add(start).cast::<v128>().add(i));
            for (i, v) in values.iter_mut().enumerate() {
                *v = i16x8_add(*v, load(old, i));
                for &input in &changes.on {
                    *v = i16x8_add(*v, load(view.weights(input, side), i));
                }
                for &input in &changes.off {
                    *v = i16x8_sub(*v, load(view.weights(input, side), i));
                }
                v128_store(new.as_mut_ptr().add(start).cast::<v128>().add(i), *v);
            }
        }
    }
}

/// Clamps the hidden layer and multiplies its first half by its second.
#[cfg(any(test, not(any(target_feature = "avx2", target_feature = "simd128"))))]
fn multiply_halves_plain(values: &Hidden, products: &mut [u8]) {
    let (a, b) = values.split_at(HIDDEN / 2);
    for ((product, &a), &b) in products.iter_mut().zip(a).zip(b) {
        let clamp = |v: i16| u32::from(v.clamp(0, HIDDEN_ONE) as u16);
        *product = ((clamp(a) * clamp(b) + 256) / 512) as u8;
    }
}

/// The weighted sums of the products for the second layer.
#[cfg(any(test, not(any(target_feature = "avx2", target_feature = "simd128"))))]
fn second_layer_plain(products: &Products, weights: &SecondWeights) -> [i32; SECOND] {
    let mut sums = [0; SECOND];
    for (four, weights) in products.0.as_chunks::<4>().0.iter().zip(weights) {
        for (sum, weights) in sums.iter_mut().zip(weights) {
            for (&p, &w) in four.iter().zip(weights) {
                *sum += i32::from(p) * i32::from(w);
            }
        }
    }
    sums
}

/// What the second and third layer make of the sums. Both versions round alike,
/// because they add in the same order. Products are rounded before they are added,
/// because WebAssembly has no fast way not to, and every build must search alike.
#[cfg(any(test, not(target_feature = "avx2")))]
fn small_layers_plain(sums: &[i32; SECOND], bucket: usize) -> f32 {
    let activate = |x: f32| x.clamp(0.0, 1.0) * x.clamp(0.0, 1.0);
    // Inputs with even and odd numbers are added up apart.
    let mut third = [NETWORK.third_bias[bucket], [0.0; THIRD]];
    for (i, &sum) in sums.iter().enumerate() {
        let x = activate(sum as f32 * SUM_SCALE + NETWORK.second_bias[bucket][i]);
        for (sum, w) in third[i % 2]
            .iter_mut()
            .zip(&NETWORK.third_weights[bucket][i])
        {
            *sum += x * *w;
        }
    }
    let mut output = [0.0; 8];
    for (i, w) in NETWORK.output_weights[bucket].iter().enumerate() {
        let x = activate(third[0][i] + third[1][i]);
        output[i % 8] += x * *w;
    }
    output.iter().sum::<f32>() + NETWORK.output_bias[bucket]
}

#[cfg(not(target_feature = "avx2"))]
use small_layers_plain as small_layers;

/// The same as `small_layers_plain`, eight values at a time.
#[cfg(target_feature = "avx2")]
#[inline]
fn small_layers(sums: &[i32; SECOND], bucket: usize) -> f32 {
    use std::arch::x86_64::*;
    const { assert!(SECOND == 16 && THIRD == 32) };
    // SAFETY: the build has AVX2, and all arrays hold a whole number of
    // vectors. The loads and stores do not need alignment.
    unsafe {
        let (zero, one) = (_mm256_setzero_ps(), _mm256_set1_ps(1.0));
        let multiply_add = |a, b, c| _mm256_add_ps(_mm256_mul_ps(a, b), c);
        let activate = |x| {
            let x = _mm256_min_ps(_mm256_max_ps(x, zero), one);
            _mm256_mul_ps(x, x)
        };
        let mut second = [0.0f32; SECOND];
        for i in [0, 8] {
            let x = _mm256_cvtepi32_ps(_mm256_loadu_si256(sums.as_ptr().add(i).cast()));
            let bias = _mm256_loadu_ps(NETWORK.second_bias[bucket].as_ptr().add(i));
            let x = activate(multiply_add(x, _mm256_set1_ps(SUM_SCALE), bias));
            _mm256_storeu_ps(second.as_mut_ptr().add(i), x);
        }
        let load = |values: &[f32; THIRD], i: usize| _mm256_loadu_ps(values.as_ptr().add(8 * i));
        let mut even: [_; 4] = std::array::from_fn(|i| load(&NETWORK.third_bias[bucket], i));
        let mut odd = [zero; 4];
        for (xs, weights) in second
            .as_chunks::<2>()
            .0
            .iter()
            .zip(NETWORK.third_weights[bucket].as_chunks::<2>().0)
        {
            let (a, b) = (_mm256_set1_ps(xs[0]), _mm256_set1_ps(xs[1]));
            for i in 0..4 {
                even[i] = multiply_add(a, load(&weights[0], i), even[i]);
                odd[i] = multiply_add(b, load(&weights[1], i), odd[i]);
            }
        }
        let mut sum = zero;
        for i in 0..4 {
            let x = activate(_mm256_add_ps(even[i], odd[i]));
            sum = multiply_add(x, load(&NETWORK.output_weights[bucket], i), sum);
        }
        let mut output = [0.0f32; 8];
        _mm256_storeu_ps(output.as_mut_ptr(), sum);
        output.iter().sum::<f32>() + NETWORK.output_bias[bucket]
    }
}

#[cfg(not(any(target_feature = "avx2", target_feature = "simd128")))]
use {multiply_halves_plain as multiply_halves, second_layer_plain as second_layer};

#[cfg(not(any(target_feature = "avx2", target_feature = "simd128")))]
use update_plain as update;

/// The same as `multiply_halves_plain`, 32 values at a time.
#[cfg(target_feature = "avx2")]
#[inline]
fn multiply_halves(values: &Hidden, products: &mut [u8]) {
    use std::arch::x86_64::*;
    assert_eq!(products.len(), HIDDEN / 2);
    const { assert!(HIDDEN.is_multiple_of(64)) };
    // SAFETY: the build has AVX2, and both hold a whole number of vectors. The
    // loads and stores do not need alignment.
    unsafe {
        let one = _mm256_set1_epi16(HIDDEN_ONE);
        let zero = _mm256_setzero_si256();
        let product = |i: usize| {
            let a = _mm256_loadu_si256(values.as_ptr().add(i).cast());
            let b = _mm256_loadu_si256(values.as_ptr().add(HIDDEN / 2 + i).cast());
            let a = _mm256_min_epi16(_mm256_max_epi16(a, zero), one);
            // Where b is negative so is the product, which packing turns to zero.
            let b = _mm256_min_epi16(b, one);
            // Divides by 2^15 and rounds, so shifted by 6 the result is a * b / 512.
            _mm256_mulhrs_epi16(_mm256_slli_epi16::<6>(a), b)
        };
        for i in (0..HIDDEN / 2).step_by(32) {
            // Packing works on each half of the vectors, hence the reordering.
            let bytes = _mm256_packus_epi16(product(i), product(i + 16));
            let bytes = _mm256_permute4x64_epi64::<0b11_01_10_00>(bytes);
            _mm256_storeu_si256(products.as_mut_ptr().add(i).cast(), bytes);
        }
    }
}

/// For every byte the places of its set bits.
#[cfg(target_feature = "avx2")]
static SET_BITS: [[u16; 8]; 256] = {
    let mut table = [[0; 8]; 256];
    let mut byte = 0;
    while byte < 256 {
        let (mut bit, mut count) = (0, 0);
        while bit < 8 {
            if byte >> bit & 1 == 1 {
                table[byte][count] = bit as u16;
                count += 1;
            }
            bit += 1;
        }
        byte += 1;
    }
    table
};

/// The same as `second_layer_plain`, but it skips products that are all zero.
#[cfg(target_feature = "avx2")]
#[inline]
fn second_layer(products: &Products, weights: &SecondWeights) -> [i32; SECOND] {
    use std::arch::x86_64::*;
    const { assert!(HIDDEN.is_multiple_of(32) && SECOND == 16) };
    // SAFETY: the build has AVX2. `Products` is aligned and holds a whole number
    // of vectors, and the weights of four products are two vectors.
    unsafe {
        // First list the fours to use, without branches that are hard to predict.
        // Each step writes eight entries, of which only the first few count.
        let mut list = [std::mem::MaybeUninit::<u16>::uninit(); HIDDEN / 4 + 8];
        let mut count = 0;
        let mut start = _mm_setzero_si128();
        for i in (0..HIDDEN).step_by(32) {
            let bytes = _mm256_load_si256(products.0.as_ptr().add(i).cast());
            let used = _mm256_cmpgt_epi32(bytes, _mm256_setzero_si256());
            let used = _mm256_movemask_ps(_mm256_castsi256_ps(used)) as usize;
            let places = _mm_loadu_si128(SET_BITS[used].as_ptr().cast());
            let to = list.as_mut_ptr().add(count).cast();
            _mm_storeu_si128(to, _mm_add_epi16(start, places));
            count += used.count_ones() as usize;
            start = _mm_add_epi16(start, _mm_set1_epi16(8));
        }

        let ones = _mm256_set1_epi16(1);
        let mut low = _mm256_setzero_si256();
        let mut high = _mm256_setzero_si256();
        for four in &list[..count] {
            let four = usize::from(four.assume_init());
            let p = _mm256_set1_epi32(products.0.as_ptr().cast::<i32>().add(four).read());
            let w = weights.as_ptr().add(four).cast::<__m256i>();
            // Two products of at most 127 * 127 fit 16 bits.
            let add = |sum, w| {
                let pairs = _mm256_maddubs_epi16(p, w);
                _mm256_add_epi32(sum, _mm256_madd_epi16(pairs, ones))
            };
            low = add(low, _mm256_loadu_si256(w));
            high = add(high, _mm256_loadu_si256(w.add(1)));
        }
        let mut sums = [0; SECOND];
        _mm256_storeu_si256(sums.as_mut_ptr().cast(), low);
        _mm256_storeu_si256(sums.as_mut_ptr().add(8).cast(), high);
        sums
    }
}

/// The same as `multiply_halves_plain`, 16 values at a time, for WebAssembly.
#[cfg(target_feature = "simd128")]
#[inline]
fn multiply_halves(values: &Hidden, products: &mut [u8]) {
    use std::arch::wasm32::*;
    assert_eq!(products.len(), HIDDEN / 2);
    const { assert!(HIDDEN.is_multiple_of(32)) };
    // SAFETY: both hold a whole number of vectors. The loads and stores do not
    // need alignment.
    unsafe {
        let (zero, one) = (i16x8_splat(0), i16x8_splat(HIDDEN_ONE));
        let product = |i: usize| {
            let a = v128_load(values.as_ptr().add(i).cast());
            let b = v128_load(values.as_ptr().add(HIDDEN / 2 + i).cast());
            let a = i16x8_min(i16x8_max(a, zero), one);
            // Rounds and treats negative values like the version for AVX2.
            i16x8_q15mulr_sat(i16x8_shl(a, 6), i16x8_min(b, one))
        };
        for i in (0..HIDDEN / 2).step_by(16) {
            let bytes = u8x16_narrow_i16x8(product(i), product(i + 8));
            v128_store(products.as_mut_ptr().add(i).cast(), bytes);
        }
    }
}

/// The same as `second_layer_plain`, but it skips products that are all zero.
#[cfg(target_feature = "simd128")]
#[inline]
fn second_layer(products: &Products, weights: &SecondWeights) -> [i32; SECOND] {
    use std::arch::wasm32::*;
    const { assert!(HIDDEN.is_multiple_of(16) && SECOND == 16) };
    // SAFETY: `Products` is aligned and holds a whole number of vectors, and the
    // weights of four products are four vectors.
    unsafe {
        let mut parts = [i32x4_splat(0); 4];
        for start in (0..HIDDEN / 4).step_by(4) {
            let bytes = v128_load(products.0.as_ptr().add(4 * start).cast());
            let mut used = i32x4_bitmask(i32x4_gt(bytes, i32x4_splat(0)));
            while used != 0 {
                let four = start + used.trailing_zeros() as usize;
                used &= used - 1;
                let p = i32x4_splat(products.0.as_ptr().cast::<i32>().add(four).read());
                let (even, odd) = (v128_and(p, i16x8_splat(255)), u16x8_shr(p, 8));
                let weights = weights.as_ptr().add(four).cast::<v128>();
                for (i, part) in parts.iter_mut().enumerate() {
                    let w = v128_load(weights.add(i));
                    // Two products of at most 127 * 127 fit 16 bits.
                    let pairs = i16x8_add(
                        i16x8_mul(i16x8_shr(i16x8_shl(w, 8), 8), even),
                        i16x8_mul(i16x8_shr(w, 8), odd),
                    );
                    *part = i32x4_add(*part, i32x4_extadd_pairwise_i16x8(pairs));
                }
            }
        }
        let mut sums = [0; SECOND];
        for (i, part) in parts.into_iter().enumerate() {
            v128_store(sums.as_mut_ptr().add(4 * i).cast(), part);
        }
        sums
    }
}

/// Centipawns from the point of view of the side to move.
pub fn evaluate(pos: &Position) -> i32 {
    Accumulator::new(pos).score(pos)
}

#[derive(Clone)]
struct Step {
    acc: Accumulator,
    /// The board before the move of this step.
    before: Board,
    /// How each side sees the board.
    views: [View; 2],
    /// Which halves of `acc` have been worked out yet.
    ready: [bool; 2],
    /// The scores already worked out from `acc`, by side to move. Passing the
    /// turn keeps the step but changes the side.
    scores: [Option<i32>; 2],
}

/// Evaluates positions along a line of moves. Moves are only noted when made,
/// and the hidden layers follow when a score is asked for.
pub struct Evaluator {
    /// Used up to `last`. The rest is kept as it is, because clearing a hidden
    /// layer for every move takes time.
    steps: Vec<Step>,
    last: usize,
    /// By side and view.
    latest: Vec<Latest>,
    /// Kept to save allocating it each time.
    changes: Changes,
}

impl Evaluator {
    /// Has room for `capacity` moves in a row.
    pub fn new(pos: &Position, capacity: usize) -> Evaluator {
        let empty = Step {
            acc: Accumulator::ZERO,
            before: *pos.board(),
            views: views(pos),
            ready: [false; 2],
            scores: [None; 2],
        };
        let mut steps = vec![empty; capacity + 1];
        steps[0].acc = Accumulator::new(pos);
        steps[0].ready = [true; 2];
        let latest = Latest {
            values: NETWORK.input_bias,
            board: None,
        };
        Evaluator {
            steps,
            last: 0,
            latest: vec![latest; 2 * View::COUNT],
            changes: Changes::default(),
        }
    }

    /// Call before `m` is played in `pos`.
    #[inline]
    pub fn make(&mut self, pos: &Position, m: Move) {
        let mut views = self.steps[self.last].views;
        if pos.piece_on(m.from()) == Some(PieceType::King) {
            let side = pos.side_to_move();
            views[side.index()] = View::new(side, m.to());
        }
        self.last += 1;
        let step = &mut self.steps[self.last];
        step.before = *pos.board();
        step.views = views;
        step.ready = [false; 2];
        step.scores = [None; 2];
    }

    #[inline]
    pub fn unmake(&mut self) {
        self.last -= 1;
    }

    /// Works out both halves for `pos`, reached by the moves made so far. Both at once,
    /// because most of them have the same changes to make.
    fn bring_up_to_date(&mut self, pos: &Position) {
        let last = self.last;
        // The last step worked out for each side.
        let mut from = [last; 2];
        for side in 0..2 {
            while !self.steps[from[side]].ready[side] {
                from[side] -= 1;
                // What was worked out for a board seen in another way is of no use.
                if self.steps[from[side]].views[side] != self.steps[from[side] + 1].views[side] {
                    from[side] += 1;
                    self.start_from_latest(pos, side, from[side]);
                    break;
                }
            }
        }
        for i in from[0].min(from[1]) + 1..=last {
            let after = if i == last {
                pos.board()
            } else {
                &self.steps[i + 1].before
            };
            let before = &self.steps[i].before;
            let touched = pairs::touched(before, after);
            let views = self.steps[i].views;
            self.changes.find(before, after, touched, flips(views));
            let (done, rest) = self.steps.split_at_mut(i);
            for side in 0..2 {
                if i > from[side] {
                    let (old, new) = (&done[i - 1].acc.0[side], &mut rest[0].acc.0[side]);
                    update(old, new, &self.changes, side, views[side]);
                    rest[0].ready[side] = true;
                }
            }
        }
    }

    /// For a side that sees the board in another way than before the move of step `i`.
    fn start_from_latest(&mut self, pos: &Position, side: usize, i: usize) {
        /// With more squares changed it is quicker to start over.
        const MOST: u32 = 12;
        let views = self.steps[i].views;
        let (view, flips) = (views[side], flips(views));
        let (steps, later) = self.steps.split_at_mut(i + 1);
        let step = &mut steps[i];
        let board = if i == self.last {
            pos.board()
        } else {
            &later[0].before
        };
        let latest = &mut self.latest[side * View::COUNT + view.index()];
        let near = latest.board.as_ref().and_then(|old| {
            let touched = pairs::touched(old, board);
            (touched.count() <= MOST).then_some((old, touched))
        });
        if let Some((old, touched)) = near {
            self.changes.find(old, board, touched, flips);
        } else {
            self.changes.all(board, flips);
            latest.values = NETWORK.input_bias;
        }
        update(
            &latest.values,
            &mut step.acc.0[side],
            &self.changes,
            side,
            view,
        );
        step.ready[side] = true;
        latest.values = step.acc.0[side];
        latest.board = Some(*board);
    }

    /// Centipawns for the side to move in `pos`, reached by the moves made so far.
    pub fn evaluate(&mut self, pos: &Position) -> i32 {
        let side = pos.side_to_move().index();
        if let Some(score) = self.steps[self.last].scores[side] {
            return score;
        }
        self.bring_up_to_date(pos);
        let step = &mut self.steps[self.last];
        let score = step.acc.score(pos);
        step.scores[side] = Some(score);
        score
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn updates_match_starting_over() {
        // Castling both ways, en passant, promotions and captures.
        for fen in [
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R b KQkq - 0 1",
            "n1n5/PPPk4/8/8/8/8/4Kppp/5N1N b - - 0 1",
            "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
            "rnbqkbnr/ppp1p1pp/8/3pPp2/8/8/PPPP1PPP/RNBQKBNR w KQkq f6 0 3",
            // Kings about to change how they see the board, in either direction.
            "8/3k4/8/2p5/5P2/8/3K4/8 w - - 0 1",
            "3r4/4k3/8/2p5/5P2/8/4K3/3R4 b - - 0 1",
        ] {
            let mut pos: Position = fen.parse().unwrap();
            let mut evaluator = Evaluator::new(&pos, 8);
            walk(&mut pos, &mut evaluator, 3);
        }
    }

    fn walk(pos: &mut Position, evaluator: &mut Evaluator, depth: u32) {
        // Skipping some levels exercises several updates at once.
        if depth != 1 {
            assert_eq!(evaluator.evaluate(pos), evaluate(pos));
            assert_eq!(evaluator.steps[evaluator.last].acc, Accumulator::new(pos));
        }
        if depth == 0 {
            return;
        }
        for &m in pos.legal_moves().iter() {
            evaluator.make(pos, m);
            let undo = pos.make(m);
            walk(pos, evaluator, depth - 1);
            pos.unmake(m, undo);
            evaluator.unmake();
        }
    }

    #[test]
    fn fast_and_plain_updates_agree() {
        let numbers = |from: usize, count: usize| {
            (0..count)
                .map(|i| [((from + i * 7919) % PAIRS) as u32; 2])
                .collect()
        };
        for (on, off) in [(0, 0), (1, 0), (0, 3), (9, 5), (120, 2)] {
            let changes = Changes {
                on: vec![[5, 700]; on.min(3)],
                off: vec![[9, 400]; off.min(2)],
                pairs: pairs::Changes {
                    on: numbers(on, on),
                    off: numbers(500, off),
                },
            };
            let view = View { mirror: 7, area: 2 };
            let old = std::array::from_fn(|i| (i % 300) as i16 - 100);
            let (mut fast, mut plain) = ([0; HIDDEN], [0; HIDDEN]);
            update(&old, &mut fast, &changes, 1, view);
            update_plain(&old, &mut plain, &changes, 1, view);
            assert_eq!(fast, plain);
        }
        let weights = std::array::from_fn(|i| (i * 31 % 255) as u8 as i8);
        assert_eq!(unpack(&pack(&weights)), weights);
    }

    #[test]
    fn weights_fit_the_fast_sum() {
        let weights = NETWORK.second_weights.as_flattened().as_flattened();
        assert!(weights.as_flattened().iter().all(|&w| w >= -127));
    }

    #[test]
    fn fast_and_plain_layers_agree() {
        for offset in 0..50 {
            // Up to 499, with a stretch of zeros.
            let values = std::array::from_fn(|i| match i {
                100..120 => 0,
                _ => ((i * 37 + offset * 11) % 700) as i16 - 200,
            });
            let mut products = Products([0; HIDDEN]);
            let mut plain = [0; HIDDEN / 2];
            multiply_halves(&values, &mut products.0[..HIDDEN / 2]);
            multiply_halves_plain(&values, &mut plain);
            assert_eq!(products.0[..HIDDEN / 2], plain);
            products.0[HIDDEN / 2..].fill(127);

            // The greatest weights allowed are 127, in some places on end.
            let weight = |i: usize| match i % 1000 {
                0..100 => 127,
                n => ((n * 53 + offset * 7) % 255) as u8 as i8,
            };
            let weights = std::array::from_fn(|i| {
                std::array::from_fn(|j| {
                    std::array::from_fn(|k| weight(i * 64 + j * 4 + k).max(-127))
                })
            });
            let sums = second_layer(&products, &weights);
            assert_eq!(sums, second_layer_plain(&products, &weights));
            let sums = sums.map(|sum| sum / 50);
            for bucket in 0..OUTPUTS {
                assert_eq!(
                    small_layers(&sums, bucket),
                    small_layers_plain(&sums, bucket)
                );
            }
        }
    }
}
