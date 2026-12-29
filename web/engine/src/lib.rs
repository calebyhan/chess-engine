//! The engine for a web page. Everything runs on the calling thread.
//!
//! The page writes text to the buffer that `input` returns and then calls one of
//! the other functions. Answers come back through `send`, a line at a time, in the
//! words of UCI.

use chess_engine::bench;
use chess_engine::game::{Game, Outcome};
use chess_engine::position::Position;
use chess_engine::search::{Limits, MATE, search};
use chess_engine::table::Table;
use chess_engine::time::Budget;
use chess_engine::types::Move;
use std::cell::RefCell;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

const HASH_MEGABYTES: usize = 32;

struct Engine {
    input: Vec<u8>,
    game: Game,
    table: Table,
}

thread_local! {
    static ENGINE: RefCell<Engine> = RefCell::new(Engine {
        input: Vec::new(),
        game: Game::new(Position::startpos()),
        table: Table::new(HASH_MEGABYTES),
    });
}

mod page {
    #[link(wasm_import_module = "page")]
    unsafe extern "C" {
        pub fn send(text: *const u8, length: usize);
    }
}

fn send(line: &str) {
    // SAFETY: the page only reads the text, before it returns.
    unsafe { page::send(line.as_ptr(), line.len()) }
}

fn with_engine<T>(f: impl FnOnce(&mut Engine) -> T) -> T {
    ENGINE.with_borrow_mut(f)
}

/// Makes room for `length` bytes of text and returns where to write them.
#[unsafe(no_mangle)]
pub extern "C" fn input(length: usize) -> *mut u8 {
    with_engine(|e| {
        e.input.clear();
        e.input.resize(length, 0);
        e.input.as_mut_ptr()
    })
}

/// Reads a position from the input: a FEN, then a line with the moves played since.
/// Returns whether it is valid. If not, the reason is sent.
#[unsafe(no_mangle)]
pub extern "C" fn set_position() -> bool {
    with_engine(|e| match parse(&e.input) {
        Ok(game) => {
            e.game = game;
            true
        }
        Err(reason) => {
            send(&format!("error {reason}"));
            false
        }
    })
}

fn parse(input: &[u8]) -> Result<Game, String> {
    let text = std::str::from_utf8(input).map_err(|e| e.to_string())?;
    let (fen, moves) = text.split_once('\n').unwrap_or((text, ""));
    let position: Position = fen
        .parse()
        .map_err(|e: chess_engine::fen::FenError| e.to_string())?;
    let mut game = Game::new(position);
    for uci in moves.split_whitespace() {
        let m = game
            .parse_move(uci)
            .ok_or_else(|| format!("illegal move '{uci}'"))?;
        let _ = game.make(m);
    }
    Ok(game)
}

/// Forgets what earlier searches found.
#[unsafe(no_mangle)]
pub extern "C" fn new_game() {
    with_engine(|e| e.table.clear());
}

/// Plays at full strength. Sends an `info` line for every depth, then `bestmove`.
#[unsafe(no_mangle)]
pub extern "C" fn go(milliseconds: u32) {
    let limits = Limits {
        budget: Budget {
            soft: None,
            hard: Some(Duration::from_millis(milliseconds.into())),
        },
        ..Limits::default()
    };
    with_engine(|e| {
        e.table.start_search();
        let result = search(
            e.game.clone(),
            limits,
            &e.table,
            Instant::now(),
            &AtomicBool::new(false),
            &mut |report| send(&format!("info {report}")),
        );
        send_best(result.best);
    });
}

/// Plays below full strength. Scores every move with a search of `nodes`, then picks
/// one at random. A move `spread` centipawns worse than the best is about a third as
/// likely, and one more than `most` worse is never played.
#[unsafe(no_mangle)]
pub extern "C" fn go_weak(nodes: u32, spread: u32, most: u32, seed: u32) {
    let limits = Limits {
        nodes: Some(nodes.into()),
        ..Limits::default()
    };
    with_engine(|e| {
        e.table.start_search();
        let mut scored: Vec<(Move, i32)> = Vec::new();
        for &m in e.game.position().legal_moves().iter() {
            let mut game = e.game.clone();
            let _ = game.make(m);
            let score = match game.outcome() {
                Some(Outcome::Checkmate) => MATE,
                Some(_) => 0,
                None => {
                    let stop = AtomicBool::new(false);
                    let start = Instant::now();
                    -search(game, limits, &e.table, start, &stop, &mut |_| {}).score
                }
            };
            scored.push((m, score));
        }
        send_best(pick(&scored, spread, most, seed));
    });
}

fn pick(scored: &[(Move, i32)], spread: u32, most: u32, seed: u32) -> Option<Move> {
    let best = scored.iter().map(|s| s.1).max()?;
    let weight = |score: i32| {
        let loss = (best - score) as u32;
        if loss > most {
            0.0
        } else {
            (-f64::from(loss) / f64::from(spread.max(1))).exp()
        }
    };
    let total: f64 = scored.iter().map(|s| weight(s.1)).sum();
    let mut left = total * f64::from(seed) / (f64::from(u32::MAX) + 1.0);
    let chosen = scored.iter().find(|s| {
        left -= weight(s.1);
        left < 0.0
    });
    // Rounding can leave a little over. The best move is then as good as any.
    chosen
        .or_else(|| scored.iter().find(|s| s.1 == best))
        .map(|s| s.0)
}

fn send_best(best: Option<Move>) {
    match best {
        Some(m) => send(&format!("bestmove {m}")),
        None => send("bestmove 0000"),
    }
}

/// The engine's usual check: the node count must be that of the normal build.
#[unsafe(no_mangle)]
pub extern "C" fn run_bench() {
    let (nodes, elapsed) = bench::run(bench::DEFAULT_DEPTH);
    let speed = nodes as f64 / elapsed.as_secs_f64();
    send(&format!("bench {nodes} nodes {speed:.0} nps"));
}
