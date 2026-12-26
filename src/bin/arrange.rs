//! Puts the hidden values of the built-in network in the order that makes it
//! fastest. No score changes.
//!
//! Usage: arrange <data file> <new network file>
//!
//! The engine skips four products in a row when all are zero, so this puts those
//! together that tend to be zero in the same positions.

use chess_engine::data::{RECORD_BYTES, fen};
use chess_engine::network::{PRODUCTS, arranged, used_products};
use chess_engine::position::Position;

/// Positions to look at.
const SAMPLE: usize = 20_000;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [data, output] = &args[..] else {
        panic!("Usage: arrange <data file> <new network file>");
    };
    let data = std::fs::read(data).expect("a data file");
    let (records, _) = data.as_chunks::<RECORD_BYTES>();
    // For each product one bit for each side of each position.
    let mut used = vec![Vec::new(); PRODUCTS];
    let step = (records.len() / SAMPLE).max(1);
    for (n, record) in records.iter().step_by(step).enumerate() {
        let position: Position = fen(record).parse().expect("a position");
        for (side, flags) in used_products(&position).iter().enumerate() {
            let bit = 2 * n + side;
            for (bits, &flag) in used.iter_mut().zip(flags) {
                if bit % 64 == 0 {
                    bits.push(0u64);
                }
                bits[bit / 64] |= u64::from(flag) << (bit % 64);
            }
        }
    }
    let count = |bits: &[u64]| bits.iter().map(|b| b.count_ones()).sum::<u32>();
    // How far two are used in the same positions, in millionths.
    let together = |a: &[u64], b: &[u64]| {
        let (both, any) = a.iter().zip(b).fold((0, 0), |(both, any), (a, b)| {
            (
                both + u64::from((a & b).count_ones()),
                any + u64::from((a | b).count_ones()),
            )
        });
        both * 1_000_000 / any.max(1)
    };
    let work = |order: &[usize]| {
        let fours = order.as_chunks::<4>().0.iter().map(|four| {
            let any = |i: usize| four.iter().fold(0, |any, &p| any | used[p][i]);
            (0..used[0].len()).map(|i| any(i).count_ones()).sum::<u32>()
        });
        fours.sum::<u32>()
    };

    // The busiest one left starts each four, joined by those most like it.
    let mut left: Vec<usize> = (0..PRODUCTS).collect();
    left.sort_by_key(|&p| count(&used[p]));
    let mut order = Vec::new();
    while let Some(first) = left.pop() {
        order.push(first);
        let mut any = used[first].clone();
        for _ in 1..4 {
            let best = (0..left.len()).max_by_key(|&i| together(&any, &used[left[i]]));
            let next = left.remove(best.expect("a multiple of four"));
            any.iter_mut().zip(&used[next]).for_each(|(a, b)| *a |= b);
            order.push(next);
        }
    }
    let before: Vec<usize> = (0..PRODUCTS).collect();
    println!("work {} before, {} after", work(&before), work(&order));
    std::fs::write(output, arranged(&order)).expect("could not write the network");
}
