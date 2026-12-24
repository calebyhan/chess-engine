use chess_engine::bench::bench;
use chess_engine::game::Game;
use chess_engine::network::evaluate;
use chess_engine::search::{Limits, MATE, SearchResult, search};
use chess_engine::table::Table;
use chess_engine::types::Color;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

fn game(fen: &str) -> Game {
    Game::new(fen.parse().unwrap())
}

fn run_with(game: Game, limits: Limits, table: &Table) -> SearchResult {
    let stop = AtomicBool::new(false);
    search(game, limits, table, Instant::now(), &stop, &mut |_| {})
}

fn run(game: Game, limits: Limits) -> SearchResult {
    run_with(game, limits, &Table::new(1))
}

fn to_depth(game: Game, depth: u32) -> SearchResult {
    let limits = Limits {
        depth: Some(depth),
        ..Limits::default()
    };
    run(game, limits)
}

/// Exponential in open positions, so the depths used with it are small.
///
/// The search's rules with no pruning, ordering or bookkeeping. Below `depth`
/// zero it follows only captures, promotions and replies to checks.
fn minimax(game: &mut Game, depth: u32, ply: usize) -> i32 {
    let quiescence = depth == 0;
    if ply > 0 && game.position().has_insufficient_material() {
        return 0;
    }
    let moves = game.position().legal_moves();
    let in_check = !game.position().checkers().is_empty();
    // Quiescence does not notice stalemate.
    if moves.is_empty() && (in_check || !quiescence) {
        return if in_check { ply as i32 - MATE } else { 0 };
    }
    if ply > 0 && game.position().halfmove_clock() >= 100 {
        return 0;
    }
    let mut best = -MATE;
    if quiescence && !in_check {
        best = evaluate(game.position());
    }
    for &m in moves.iter() {
        if quiescence && !in_check && !m.is_capture() && m.promotion().is_none() {
            continue;
        }
        let undo = game.make(m);
        let repeated = !quiescence && game.is_search_repetition(ply + 1);
        let score = if repeated {
            0
        } else {
            -minimax(game, depth.saturating_sub(1), ply + 1)
        };
        game.unmake(m, undo);
        best = best.max(score);
    }
    best
}

#[test]
fn alpha_beta_scores_equal_plain_minimax() {
    for (fen, depth) in [
        (
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            2,
        ),
        ("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1", 4),
        ("8/8/1p1k4/p1p2p2/P1P2P2/1P1K4/8/8 w - - 4 45", 6),
        ("8/5k2/8/8/8/8/4K1P1/7R w - - 97 80", 5),
        ("2r3k1/pp3ppp/4p3/3pP3/3P4/1P3N2/P4PPP/2R3K1 b - - 0 22", 3),
        ("8/P5k1/8/8/8/8/p5K1/8 w - - 0 1", 5),
    ] {
        for depth in 1..=depth {
            let expected = minimax(&mut game(fen), depth, 0);
            // Without a table, which mixes in results from other depths,
            // and without the shortcuts that trade accuracy for depth.
            let limits = Limits {
                depth: Some(depth),
                full_width: true,
                ..Limits::default()
            };
            let found = run_with(game(fen), limits, &Table::new(0)).score;
            assert_eq!(found, expected, "{fen} at depth {depth}");
        }
    }
}

#[test]
fn finds_mates_at_the_right_distance() {
    for (fen, depth, score, best) in [
        ("6k1/5ppp/8/8/8/8/8/R3K3 w - - 0 1", 1, MATE - 1, "a1a8"),
        ("7k/R7/8/8/8/8/8/1R2K3 b - - 0 1", 2, 2 - MATE, "h8g8"),
        // Mate on the hundredth halfmove comes before the fifty-move rule.
        ("7k/R7/8/8/8/8/8/1R2K3 w - - 99 90", 3, MATE - 1, "b1b8"),
    ] {
        // The shortcuts can put off a mate by a few iterations.
        let limits = Limits {
            depth: Some(depth),
            full_width: true,
            ..Limits::default()
        };
        let result = run(game(fen), limits);
        assert_eq!(result.score, score, "{fen}");
        assert_eq!(result.best.unwrap().to_string(), best, "{fen}");
    }
    let mate_in_two = "7k/8/8/8/8/8/R7/1R2K3 w - - 0 1";
    let limits = Limits {
        depth: Some(3),
        full_width: true,
        ..Limits::default()
    };
    assert_eq!(run(game(mate_in_two), limits).score, MATE - 3);
    // With them, as in real games, a little more depth must still find it.
    assert_eq!(to_depth(game(mate_in_two), 10).score, MATE - 3);
}

#[test]
fn draws_score_zero() {
    // A rook up, but the next quiet move reaches the fifty-move limit.
    let fifty = to_depth(game("8/5k2/8/8/8/8/4K3/7R w - - 99 90"), 3);
    assert_eq!(fifty.score, 0);
    // The last pawn falls, leaving bare kings.
    let bare = to_depth(game("8/8/8/8/8/5k2/5p2/5K2 b - - 99 90"), 1);
    assert_eq!(bare.score, 0);
}

/// White is a rook down, but Qe8+ Kh7 Qh5+ Kg8 is forced and can go on for ever.
#[test]
fn takes_a_perpetual_check_when_losing() {
    let result = to_depth(game("6k1/6p1/8/7Q/8/8/rq6/7K w - - 0 1"), 5);
    assert_eq!(result.score, 0);
}

#[test]
fn no_legal_moves_gives_no_best_move() {
    let result = to_depth(game("7k/5Q2/8/8/8/8/6PK/8 b - - 0 1"), 3);
    assert!(result.best.is_none());
}

#[test]
fn node_limit_is_kept_and_still_gives_a_move() {
    for nodes in [1, 2, 500, 20_000] {
        let limits = Limits {
            nodes: Some(nodes),
            ..Limits::default()
        };
        let result = run(
            game("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1"),
            limits,
        );
        assert!(result.best.is_some());
        assert!(result.nodes <= nodes + 1, "{} of {nodes}", result.nodes);
    }
}

#[test]
fn bench_repeats_exactly() {
    assert_eq!(bench(2).0, bench(2).0);
}

/// Swapping the colours and flipping the board must not change the score.
#[test]
fn evaluation_is_symmetric() {
    for fen in [
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w - - 0 1",
        "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
    ] {
        let original = game(fen);
        let (board, rest) = fen.split_once(' ').unwrap();
        let flipped: Vec<String> = board
            .split('/')
            .rev()
            .map(|rank| {
                let swap = |c: char| {
                    if c.is_ascii_uppercase() {
                        c.to_ascii_lowercase()
                    } else {
                        c.to_ascii_uppercase()
                    }
                };
                rank.chars().map(swap).collect()
            })
            .collect();
        let mirrored = game(&format!(
            "{} {}",
            flipped.join("/"),
            rest.replacen('w', "b", 1)
        ));
        assert_eq!(mirrored.position().side_to_move(), Color::Black);
        assert_eq!(
            evaluate(original.position()),
            evaluate(mirrored.position()),
            "{fen}"
        );
    }
    // The network has learnt that moving first helps, but by less than a pawn.
    let start = evaluate(Game::new(chess_engine::position::Position::startpos()).position());
    assert!(start.abs() < 100, "{start}");
    // Bare endings are rare in training, so their scores are less certain.
    for (board, least) in [
        ("4k3/pppppppp/8/8/8/8/PPPPPPPP/Q3K3", 800),
        ("4k3/8/8/8/8/8/8/Q3K3", 400),
    ] {
        let up = evaluate(game(&format!("{board} w - - 0 1")).position());
        let down = evaluate(game(&format!("{board} b - - 0 1")).position());
        assert!(up > least && down < -least, "{board}: {up} {down}");
    }
}

/// Won only by a long king walk, which takes a table to see this quickly.
#[test]
fn table_solves_a_deep_pawn_ending() {
    let limits = Limits {
        nodes: Some(20_000_000),
        ..Limits::default()
    };
    let fine = game("8/k7/3p4/p2P1p2/P2P1P2/8/8/K7 w - - 0 1");
    let result = run_with(fine, limits, &Table::new(16));
    assert_eq!(result.best.unwrap().to_string(), "a1b1");
}
