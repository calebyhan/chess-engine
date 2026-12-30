use chess_engine::game::{Game, Outcome};
use chess_engine::position::Position;
use chess_engine::time::Clock;
use chess_engine::types::Color;
use std::time::Duration;

fn game(fen: &str) -> Game {
    Game::new(fen.parse().unwrap())
}

fn play(game: &mut Game, moves: &str) {
    for uci in moves.split_whitespace() {
        let m = game.parse_move(uci).unwrap_or_else(|| panic!("{uci}"));
        let _ = game.make(m);
    }
}

#[test]
fn threefold_needs_three_occurrences() {
    let shuffle = "g1f3 g8f6 f3g1 f6g8";
    let mut g = Game::new(Position::startpos());
    play(&mut g, shuffle);
    assert_eq!(g.outcome(), None);
    // Once before the search root is not enough, but inside the search it is.
    assert!(!g.is_search_repetition(3));
    assert!(g.is_search_repetition(4));
    play(&mut g, shuffle);
    assert_eq!(g.outcome(), Some(Outcome::Repetition));
    assert!(g.is_search_repetition(1));
}

#[test]
fn losing_castling_rights_makes_a_new_position() {
    let mut g = game("4k3/8/8/8/8/8/8/4K2R w K - 0 1");
    let shuffle = "h1g1 e8d8 g1h1 d8e8";
    play(&mut g, shuffle);
    play(&mut g, shuffle);
    // The first position had castling rights, so this is only the second.
    assert_eq!(g.outcome(), None);
    play(&mut g, shuffle);
    assert_eq!(g.outcome(), Some(Outcome::Repetition));
}

#[test]
fn outcomes() {
    for (fen, expected) in [
        ("7k/5Q2/8/8/8/8/6PK/8 b - - 0 1", Some(Outcome::Stalemate)),
        (
            "R5k1/5ppp/8/8/8/8/8/4K3 b - - 0 1",
            Some(Outcome::Checkmate),
        ),
        (
            "R5k1/5ppp/8/8/8/8/8/4K3 b - - 100 90",
            Some(Outcome::Checkmate),
        ),
        (
            "8/5k2/8/8/8/8/4K3/7R w - - 100 90",
            Some(Outcome::FiftyMoves),
        ),
        ("8/5k2/8/8/8/8/4K3/7R w - - 99 90", None),
    ] {
        assert_eq!(game(fen).outcome(), expected, "{fen}");
    }
}

#[test]
fn insufficient_material() {
    for (pieces, drawn) in [
        ("4k3/8/8/8/8/8/8/4K3", true),
        ("4k3/8/8/8/8/8/8/4KN2", true),
        ("4kb2/8/8/8/8/8/8/4K3", true),
        ("2b1k3/8/8/8/8/8/8/4KB2", true),  // both on light squares
        ("4kb2/8/8/8/8/8/8/4KB2", false),  // opposite colours
        ("4k3/8/8/8/8/8/8/2B1KB2", false), // one side has both
        ("4k3/8/8/8/8/8/8/3NKN2", false),
        ("4kn2/8/8/8/8/8/8/4KN2", false),
        ("4k3/8/8/8/8/8/4P3/4K3", false),
        ("4k3/8/8/8/8/8/8/R3K3", false),
    ] {
        let pos: Position = format!("{pieces} w - - 0 1").parse().unwrap();
        assert_eq!(pos.has_insufficient_material(), drawn, "{pieces}");
    }
}

#[test]
fn time_budget_never_overspends() {
    let ms = Duration::from_millis;
    let overhead = ms(10);
    for time in [0, 1, 11, 50, 200, 1_000, 60_000, 3_600_000] {
        for increment in [0, 10, 5_000] {
            for moves_to_go in [None, Some(0), Some(1), Some(40)] {
                let clock = Clock {
                    time: [None, Some(ms(time))],
                    increment: [ms(increment); 2],
                    moves_to_go,
                    move_time: None,
                };
                let budget = clock.budget(Color::Black, overhead);
                let (soft, hard) = (budget.soft.unwrap(), budget.hard.unwrap());
                assert!(soft <= hard);
                let available = ms(time).saturating_sub(overhead);
                assert!(hard <= (available / 2).max(ms(1)), "{clock:?} {budget:?}");
                // The other side has no clock, so its search is unlimited.
                assert_eq!(clock.budget(Color::White, overhead).hard, None);
            }
        }
    }
}

/// Compares the quick look for a repetition with trying every move, in long
/// aimless games with few pawns, where repetitions are common.
#[test]
fn can_repeat_agrees_with_trying_every_move() {
    let mut state = 7u64;
    let mut random = |n: usize| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) as usize % n
    };
    let mut found = [0; 2];
    for fen in [
        "4k3/8/8/8/8/8/8/R3K2R w KQ - 0 1",
        "4k2b/8/8/3p4/3P4/8/8/B3K3 b - - 0 1",
        "3qk3/8/8/2p5/2P5/8/8/3QK3 w - - 0 1",
        "4k1n1/8/8/8/8/8/8/1N2K3 w - - 0 1",
    ] {
        for _ in 0..200 {
            let mut g = game(fen);
            let mut before = None;
            for _ in 0..60 {
                let moves = g.position().legal_moves();
                if moves.is_empty() {
                    break;
                }
                for ply in [1, 3, 6, 20] {
                    let expected = moves.iter().any(|&m| {
                        let undo = g.make(m);
                        let repeats = g.is_search_repetition(ply + 1);
                        g.unmake(m, undo);
                        repeats
                    });
                    assert_eq!(g.can_repeat(ply), expected, "{fen} at ply {ply}");
                    found[usize::from(expected)] += 1;
                }
                // Often go back and forth, as aimless games seldom repeat.
                let quiet = |&&m: &&chess_engine::types::Move| !m.is_capture();
                let back = moves
                    .iter()
                    .filter(quiet)
                    .find(|m| Some((m.to(), m.from())) == before);
                let m = match back {
                    Some(&m) if random(3) > 0 => m,
                    _ => moves[random(moves.len())],
                };
                before = None;
                if random(2) == 0 {
                    before = Some((m.from(), m.to()));
                }
                let _ = g.make(m);
            }
        }
    }
    assert!(found[0] > 1000 && found[1] > 1000, "{found:?}");
}
