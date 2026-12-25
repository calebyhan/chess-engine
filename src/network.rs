//! Evaluation by a small neural network.
//!
//! Each side sees the board from its own end as 768 inputs, one per kind of
//! piece, owner and square. A hidden layer of `HIDDEN` values is kept for each
//! side, and a weighted sum of both gives the score for the side to move. The
//! weights of that sum depend on how many pieces are left.
//!
//! A move changes only a few inputs, so the hidden layers are updated from
//! those of the position before instead of being worked out from nothing.

use crate::position::{Position, capture_square, castling_rook};
use crate::types::{Color, Move, PieceType, Square};

const HIDDEN: usize = 1536;
const INPUTS: usize = 768;
/// Sets of output weights, each for an equal range of piece counts.
const OUTPUTS: usize = 8;
/// The network's output 1.0 in centipawns.
const SCALE: i32 = 400;
/// What 1.0 is stored as in the hidden layer, and in the output weights.
const HIDDEN_ONE: i32 = 255;
const OUTPUT_ONE: i32 = 64;
/// Keeps scores clear of mate scores.
const MAX_SCORE: i32 = 20_000;

type Hidden = [i16; HIDDEN];

/// The layout of the file the trainer writes, padded to whole 64 bytes.
#[repr(C, align(64))]
struct Network {
    input_weights: [Hidden; INPUTS],
    input_bias: Hidden,
    /// Own side first.
    output_weights: [[Hidden; 2]; OUTPUTS],
    output_bias: [i16; OUTPUTS],
}

// SAFETY: any bytes are valid 16-bit integers, and `transmute` checks the size.
static NETWORK: Network = unsafe { std::mem::transmute(*include_bytes!("../networks/net.bin")) };

/// The hidden layer before its activation, as White and as Black see it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(align(64))]
struct Accumulator([Hidden; 2]);

/// One input, numbered for White and for Black.
type Input = [u16; 2];

#[inline(always)]
fn input(color: Color, kind: PieceType, sq: Square) -> Input {
    let base = 64 * kind.index() + sq.index();
    let own = base as u16;
    let other = (base + INPUTS / 2) as u16;
    // Black sees the board upside down.
    match color {
        Color::White => [own, other ^ 56],
        Color::Black => [other, own ^ 56],
    }
}

/// The inputs a move turns on and off. Only castling turns on two.
#[derive(Clone, Copy, Default)]
struct Changes {
    on: [Input; 2],
    off: [Input; 2],
    on_count: u8,
    off_count: u8,
}

impl Changes {
    fn turn_on(&mut self, input: Input) {
        self.on[usize::from(self.on_count)] = input;
        self.on_count += 1;
    }

    fn turn_off(&mut self, input: Input) {
        self.off[usize::from(self.off_count)] = input;
        self.off_count += 1;
    }

    /// Of `m`, which is about to be played in `pos`.
    fn of(pos: &Position, m: Move) -> Changes {
        let us = pos.side_to_move();
        let kind = pos.piece_on(m.from()).expect("move from an empty square");
        let mut changes = Changes::default();
        changes.turn_off(input(us, kind, m.from()));
        changes.turn_on(input(us, m.promotion().unwrap_or(kind), m.to()));
        if m.is_capture() {
            let sq = capture_square(m);
            let captured = pos.piece_on(sq).expect("capture of an empty square");
            changes.turn_off(input(us.flip(), captured, sq));
        }
        if let Some((from, to)) = castling_rook(m) {
            changes.turn_off(input(us, PieceType::Rook, from));
            changes.turn_on(input(us, PieceType::Rook, to));
        }
        changes
    }
}

impl Accumulator {
    const ZERO: Accumulator = Accumulator([[0; HIDDEN]; 2]);

    /// Worked out from nothing but the position.
    fn new(pos: &Position) -> Accumulator {
        let mut acc = Accumulator([NETWORK.input_bias; 2]);
        for color in [Color::White, Color::Black] {
            for kind in PieceType::ALL {
                for sq in pos.pieces(color, kind) {
                    let input = input(color, kind, sq);
                    for (values, i) in acc.0.iter_mut().zip(input) {
                        let weights = &NETWORK.input_weights[usize::from(i)];
                        for (v, w) in values.iter_mut().zip(weights) {
                            *v += w;
                        }
                    }
                }
            }
        }
        acc
    }

    /// Sets this to `before` with `changes` applied, in one pass per side.
    #[inline]
    fn update(&mut self, before: &Accumulator, changes: &Changes) {
        for side in 0..2 {
            let weights = |input: Input| &NETWORK.input_weights[usize::from(input[side])];
            let (new, old) = (&mut self.0[side], &before.0[side]);
            let (on, off) = (weights(changes.on[0]), weights(changes.off[0]));
            match (changes.on_count, changes.off_count) {
                (1, 1) => {
                    for i in 0..HIDDEN {
                        new[i] = old[i] + on[i] - off[i];
                    }
                }
                (1, 2) => {
                    let off2 = weights(changes.off[1]);
                    for i in 0..HIDDEN {
                        new[i] = old[i] + on[i] - off[i] - off2[i];
                    }
                }
                _ => {
                    let (on2, off2) = (weights(changes.on[1]), weights(changes.off[1]));
                    for i in 0..HIDDEN {
                        new[i] = old[i] + on[i] - off[i] + on2[i] - off2[i];
                    }
                }
            }
        }
    }

    /// Centipawns for the side to move in `pos`, which this must belong to.
    fn score(&self, pos: &Position) -> i32 {
        let us = pos.side_to_move().index();
        // From 2 to 32 pieces.
        let bucket = (pos.occupied().count() as usize - 2) / 32usize.div_ceil(OUTPUTS);
        let weights = &NETWORK.output_weights[bucket];
        let sum = output_sum(&self.0[us], &weights[0]) + output_sum(&self.0[us ^ 1], &weights[1]);
        // The activation squares its input, which leaves one factor too many.
        let output = sum / HIDDEN_ONE + i32::from(NETWORK.output_bias[bucket]);
        let score = i64::from(output) * i64::from(SCALE) / i64::from(HIDDEN_ONE * OUTPUT_ONE);
        score.clamp(i64::from(-MAX_SCORE), i64::from(MAX_SCORE)) as i32
    }
}

/// Sum over the hidden layer of weight times clamped value squared.
#[cfg(any(test, not(target_feature = "avx2")))]
fn output_sum_plain(values: &Hidden, weights: &Hidden) -> i32 {
    let mut sum = 0;
    for (&v, &w) in values.iter().zip(weights) {
        let v = i32::from(v).clamp(0, HIDDEN_ONE);
        sum += v * v * i32::from(w);
    }
    sum
}

#[cfg(not(target_feature = "avx2"))]
use output_sum_plain as output_sum;

/// The same sum, 16 values at a time.
#[cfg(target_feature = "avx2")]
#[inline]
fn output_sum(values: &Hidden, weights: &Hidden) -> i32 {
    use std::arch::x86_64::*;
    const LANES: usize = 16;
    // SAFETY: the build has AVX2, and both arrays hold a whole number of
    // vectors. The loads do not need alignment.
    unsafe {
        let one = _mm256_set1_epi16(HIDDEN_ONE as i16);
        let mut sum = _mm256_setzero_si256();
        for i in (0..HIDDEN).step_by(LANES) {
            let v = _mm256_loadu_si256(values.as_ptr().add(i).cast());
            let w = _mm256_loadu_si256(weights.as_ptr().add(i).cast());
            let v = _mm256_min_epi16(_mm256_max_epi16(v, _mm256_setzero_si256()), one);
            // Fits 16 bits because no output weight is beyond 127, which a test
            // checks. Multiplying by v again widens to 32 bits.
            let product = _mm256_mullo_epi16(v, w);
            sum = _mm256_add_epi32(sum, _mm256_madd_epi16(product, v));
        }
        let half = _mm_add_epi32(
            _mm256_castsi256_si128(sum),
            _mm256_extracti128_si256::<1>(sum),
        );
        let quarter = _mm_add_epi32(half, _mm_shuffle_epi32::<0b01_00_11_10>(half));
        let last = _mm_add_epi32(quarter, _mm_shuffle_epi32::<0b10_11_00_01>(quarter));
        _mm_cvtsi128_si32(last)
    }
}

/// Centipawns from the point of view of the side to move.
pub fn evaluate(pos: &Position) -> i32 {
    Accumulator::new(pos).score(pos)
}

#[derive(Clone)]
struct Step {
    acc: Accumulator,
    changes: Changes,
    /// Whether `acc` has been worked out yet.
    ready: bool,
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
}

impl Evaluator {
    /// Has room for `capacity` moves in a row.
    pub fn new(pos: &Position, capacity: usize) -> Evaluator {
        let empty = Step {
            acc: Accumulator::ZERO,
            changes: Changes::default(),
            ready: false,
            scores: [None; 2],
        };
        let mut steps = vec![empty; capacity + 1];
        steps[0].acc = Accumulator::new(pos);
        steps[0].ready = true;
        Evaluator { steps, last: 0 }
    }

    /// Call before `m` is played in `pos`.
    #[inline]
    pub fn make(&mut self, pos: &Position, m: Move) {
        self.last += 1;
        let step = &mut self.steps[self.last];
        step.changes = Changes::of(pos, m);
        step.ready = false;
        step.scores = [None; 2];
    }

    #[inline]
    pub fn unmake(&mut self) {
        self.last -= 1;
    }

    /// Centipawns for the side to move in `pos`, reached by the moves made so far.
    pub fn evaluate(&mut self, pos: &Position) -> i32 {
        let side = pos.side_to_move().index();
        let last = self.last;
        if let Some(score) = self.steps[last].scores[side] {
            return score;
        }
        let mut from = last;
        while !self.steps[from].ready {
            from -= 1;
        }
        for i in from + 1..=last {
            let (before, after) = self.steps.split_at_mut(i);
            let step = &mut after[0];
            step.acc.update(&before[i - 1].acc, &step.changes);
            step.ready = true;
        }
        let step = &mut self.steps[last];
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
    fn output_weights_fit_the_fast_sum() {
        let weights = NETWORK.output_weights.as_flattened().as_flattened();
        assert!(weights.iter().all(|w| w.abs() <= 127));
    }

    #[test]
    fn fast_and_plain_sums_agree() {
        for offset in 0..50 {
            // Up to 499, and for the weights the greatest allowed, 127.
            let values = std::array::from_fn(|i| ((i * 37 + offset * 11) % 700) as i16 - 200);
            let weights = std::array::from_fn(|i| ((i * 53 + offset * 7) % 255) as i16 - 127);
            assert_eq!(
                output_sum(&values, &weights),
                output_sum_plain(&values, &weights)
            );
        }
    }
}
