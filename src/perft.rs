//! Counts the leaf positions of the legal move tree, to check move generation.

use crate::position::Position;
use crate::types::Move;

/// Leaf count at `depth`. At the last ply it counts the generated moves instead
/// of playing them, which is faster and gives the same number.
pub fn perft(pos: &mut Position, depth: u32) -> u64 {
    count::<true>(pos, depth)
}

/// Same count as `perft`, but plays and takes back every move, leaves included.
pub fn perft_full(pos: &mut Position, depth: u32) -> u64 {
    count::<false>(pos, depth)
}

fn count<const BULK: bool>(pos: &mut Position, depth: u32) -> u64 {
    if depth == 0 {
        return 1;
    }
    let moves = pos.legal_moves();
    if BULK && depth == 1 {
        return moves.len() as u64;
    }
    let mut nodes = 0;
    for &m in moves.iter() {
        let undo = pos.make(m);
        nodes += count::<BULK>(pos, depth - 1);
        pos.unmake(m, undo);
    }
    nodes
}

/// Leaf count below each legal move, for finding where two generators differ.
pub fn divide(pos: &mut Position, depth: u32) -> Vec<(Move, u64)> {
    let moves = pos.legal_moves();
    let mut result = Vec::with_capacity(moves.len());
    for &m in moves.iter() {
        let undo = pos.make(m);
        result.push((m, perft(pos, depth.saturating_sub(1))));
        pos.unmake(m, undo);
    }
    result
}
