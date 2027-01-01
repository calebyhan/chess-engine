//! A fixed-depth search over fixed positions. The node count is the same on
//! every run and every machine, so it changes only when the search or the
//! evaluation does.

use crate::game::Game;
use crate::search::{Limits, STACK_BYTES, search};
use crate::table::{DEFAULT_MEGABYTES, Table};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

pub const DEFAULT_DEPTH: u32 = 11;

/// Openings, middlegames and endgames, including checks, promotions, a
/// stalemate trick and a position close to the fifty-move limit.
const POSITIONS: [&str; 12] = [
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
    "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
    "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
    "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
    "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
    "r1bqkbnr/pppp1ppp/2n5/4p3/2B1P3/5N2/PPPP1PPP/RNBQK2R b KQkq - 3 3",
    "rnbqkb1r/pp2pppp/3p1n2/8/3NP3/8/PPP2PPP/RNBQKB1R w KQkq - 1 5",
    "2r3k1/pp3ppp/4p3/3pP3/3P4/1P3N2/P4PPP/2R3K1 b - - 0 22",
    "8/8/1p1k4/p1p2p2/P1P2P2/1P1K4/8/8 w - - 4 45",
    "8/5k2/8/8/8/8/4K1P1/7R w - - 90 80",
    "7k/5Q2/8/8/8/8/6PK/8 b - - 0 1",
    "4k3/P6P/8/8/8/8/p6p/4K3 w - - 0 1",
];

/// Runs on a thread of its own, since the main one has too little stack for the deepest
/// lines when the build is not optimised for speed.
pub fn bench(depth: u32) -> (u64, Duration) {
    std::thread::Builder::new()
        .stack_size(STACK_BYTES)
        .spawn(move || run(depth))
        .expect("could not start the bench thread")
        .join()
        .expect("bench does not panic")
}

/// The same on the calling thread, for WebAssembly, where there is no other.
pub fn run(depth: u32) -> (u64, Duration) {
    let mut table = Table::new(DEFAULT_MEGABYTES);
    let start = Instant::now();
    let t = unsafe { std::arch::x86_64::_rdtsc() };
    let stop = AtomicBool::new(false);
    let limits = Limits {
        depth: Some(depth),
        ..Limits::default()
    };
    let nodes = POSITIONS
        .iter()
        .map(|fen| {
            let game = Game::new(fen.parse().expect("bench positions are valid"));
            table.clear();
            search(game, limits, &table, Instant::now(), &stop, &mut |_| {}).nodes
        })
        .sum();
    #[allow(static_mut_refs)]
    unsafe { eprintln!("{:?} find upd score steps pairs evals; total {} nodes {nodes}", crate::network::T, std::arch::x86_64::_rdtsc() - t); }
    (nodes, start.elapsed())
}
