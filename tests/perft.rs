//! Node counts against published values. Run with `cargo test --release`; the
//! deep counts are skipped in debug builds, where they would take minutes.

use chess_engine::perft::{perft, perft_full};
use chess_engine::position::Position;

const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const KIWIPETE: &str = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";
const ENDGAME: &str = "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1";

fn check(fen: &str, depth: u32, expected: u64) {
    let mut pos: Position = fen.parse().unwrap();
    let before = pos.clone();
    assert_eq!(perft(&mut pos, depth), expected, "bulk count for {fen}");
    assert_eq!(
        perft_full(&mut pos, depth),
        expected,
        "full count for {fen}"
    );
    assert_eq!(pos, before, "perft changed the position {fen}");
}

#[test]
#[cfg_attr(debug_assertions, ignore = "slow in debug builds, use --release")]
fn plan_start_position_depth_6() {
    check(START, 6, 119_060_324);
}

#[test]
#[cfg_attr(debug_assertions, ignore = "slow in debug builds, use --release")]
fn plan_kiwipete_depth_5() {
    check(KIWIPETE, 5, 193_690_690);
}

#[test]
#[cfg_attr(debug_assertions, ignore = "slow in debug builds, use --release")]
fn plan_endgame_depth_6() {
    check(ENDGAME, 6, 11_030_083);
}

#[test]
fn shallow_counts() {
    check(START, 4, 197_281);
    check(KIWIPETE, 3, 97_862);
    check(ENDGAME, 4, 43_238);
}

/// Not in the plan. These positions are heavy on promotions and checks, which
/// the plan's three cover only lightly.
#[test]
fn extra_positions() {
    check(
        "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
        4,
        422_333,
    );
    check(
        "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
        4,
        2_103_487,
    );
}
