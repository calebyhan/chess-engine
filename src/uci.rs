//! The Universal Chess Interface, spoken over standard input and output.
//!
//! The search runs in its own thread so that `stop`, `isready` and `quit` are
//! answered while it works.

use crate::bench;
use crate::game::Game;
use crate::position::Position;
use crate::search::{Limits, STACK_BYTES, search_threads};
use crate::table::{DEFAULT_MEGABYTES, Table};
use crate::time::Clock;
use std::io::{self, BufRead, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const NAME: &str = concat!("chess-engine ", env!("CARGO_PKG_VERSION"));
const AUTHOR: &str = "calebyhan";
const DEFAULT_OVERHEAD_MS: u64 = 10;
const MAX_OVERHEAD_MS: u64 = 5_000;
const MAX_MEGABYTES: usize = 65_536;
const MAX_THREADS: usize = 256;

/// Prints one line. Errors are ignored: they mean the other side has gone, and
/// the closed input ends the program.
fn send(line: impl std::fmt::Display) {
    let mut out = io::stdout().lock();
    let _ = writeln!(out, "{line}");
    let _ = out.flush();
}

/// Reads commands until `quit` or the end of the input.
pub fn run() {
    let mut engine = Engine {
        game: Game::new(Position::startpos()),
        table: Arc::new(Table::new(DEFAULT_MEGABYTES)),
        threads: 1,
        overhead: Duration::from_millis(DEFAULT_OVERHEAD_MS),
        stop: Arc::new(AtomicBool::new(false)),
        thread: None,
    };
    for line in io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        if !engine.handle(&line) {
            break;
        }
    }
    engine.finish_search();
}

struct Engine {
    game: Game,
    table: Arc<Table>,
    threads: usize,
    overhead: Duration,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Engine {
    /// Returns false when the program should end.
    fn handle(&mut self, line: &str) -> bool {
        let received = Instant::now();
        let words: Vec<&str> = line.split_whitespace().collect();
        let Some((&command, args)) = words.split_first() else {
            return true;
        };
        match command {
            "uci" => {
                send(format_args!("id name {NAME}\nid author {AUTHOR}"));
                send(format_args!(
                    "option name Hash type spin default {DEFAULT_MEGABYTES} min 1 max {MAX_MEGABYTES}"
                ));
                send(format_args!(
                    "option name Move Overhead type spin default {DEFAULT_OVERHEAD_MS} min 0 max {MAX_OVERHEAD_MS}"
                ));
                send(format_args!(
                    "option name Threads type spin default 1 min 1 max {MAX_THREADS}"
                ));
                send("uciok");
            }
            "isready" => {
                // Builds the lookup tables on the first call.
                Position::startpos().legal_moves();
                send("readyok");
            }
            "ucinewgame" => {
                self.finish_search();
                self.game = Game::new(Position::startpos());
                self.table_mut().clear();
            }
            "setoption" => self.set_option(args),
            "position" => {
                self.finish_search();
                match parse_position(args) {
                    Ok(game) => self.game = game,
                    Err(e) => send(format_args!("info string position ignored: {e}")),
                }
            }
            "go" => {
                self.finish_search();
                match parse_go(args) {
                    Ok(go) => self.start_search(go, received),
                    Err(e) => send(format_args!("info string go ignored: {e}")),
                }
            }
            "stop" => self.finish_search(),
            "bench" => {
                self.finish_search();
                let depth = args.first().and_then(|d| d.parse().ok());
                print_bench(depth.unwrap_or(bench::DEFAULT_DEPTH));
            }
            "quit" => return false,
            _ => send(format_args!("info string unknown command '{command}'")),
        }
        true
    }

    fn set_option(&mut self, args: &[&str]) {
        self.finish_search();
        // Names may contain spaces: name <words> value <number>.
        let text = args.join(" ").to_ascii_lowercase();
        let parts = text
            .strip_prefix("name ")
            .and_then(|rest| rest.split_once(" value "));
        let Some((name, value)) = parts else {
            return send("info string expected 'name' and 'value'");
        };
        let Ok(number) = value.trim().parse::<u64>() else {
            return send(format_args!("info string bad value for {name}"));
        };
        match name {
            "hash" => {
                let megabytes = (number as usize).clamp(1, MAX_MEGABYTES);
                // Free the old table first, so that both never exist at once.
                self.table = Arc::new(Table::new(0));
                self.table = Arc::new(Table::new(megabytes));
            }
            "threads" => self.threads = (number as usize).clamp(1, MAX_THREADS),
            "move overhead" => {
                self.overhead = Duration::from_millis(number.min(MAX_OVERHEAD_MS));
            }
            _ => send(format_args!("info string unknown option '{name}'")),
        }
    }

    /// Only the search thread shares the table, so it must have finished.
    fn table_mut(&mut self) -> &mut Table {
        Arc::get_mut(&mut self.table).expect("no search is running")
    }

    fn start_search(&mut self, go: Go, received: Instant) {
        let game = self.game.clone();
        let limits = Limits {
            depth: go.depth,
            nodes: go.nodes,
            budget: go
                .clock
                .budget(game.position().side_to_move(), self.overhead),
            full_width: false,
            helper: 0,
        };
        self.stop.store(false, Ordering::Relaxed);
        let stop = Arc::clone(&self.stop);
        self.table_mut().start_search();
        let table = Arc::clone(&self.table);
        let threads = self.threads;
        let handle = thread::Builder::new()
            .name("search".into())
            .stack_size(STACK_BYTES)
            .spawn(move || {
                let result = search_threads(
                    threads,
                    game,
                    limits,
                    &table,
                    received,
                    &stop,
                    &mut |report| {
                        send(format_args!("info {report}"));
                    },
                );
                // After `go infinite` the answer must wait for `stop`.
                while go.infinite && !stop.load(Ordering::Relaxed) {
                    thread::sleep(Duration::from_millis(1));
                }
                match result.best {
                    Some(m) => send(format_args!("bestmove {m}")),
                    None => send("bestmove 0000"),
                }
            })
            .expect("could not start the search thread");
        self.thread = Some(handle);
    }

    /// Stops any running search and waits for its `bestmove`.
    fn finish_search(&mut self) {
        if let Some(thread) = self.thread.take() {
            self.stop.store(true, Ordering::Relaxed);
            thread.join().expect("the search thread panicked");
        }
    }
}

pub fn print_bench(depth: u32) {
    let (nodes, elapsed) = bench::bench(depth);
    let nps = nodes as f64 / elapsed.as_secs_f64();
    send(format_args!("{nodes} nodes {nps:.0} nps"));
}

/// Parses what follows `position`.
fn parse_position(args: &[&str]) -> Result<Game, String> {
    let split = args.iter().position(|&w| w == "moves");
    let (setup, moves) = match split {
        Some(i) => (&args[..i], &args[i + 1..]),
        None => (args, &[][..]),
    };
    let pos = match setup {
        ["startpos"] => Position::startpos(),
        ["fen", fen @ ..] => fen
            .join(" ")
            .parse()
            .map_err(|e: crate::fen::FenError| e.to_string())?,
        _ => return Err("expected 'startpos' or 'fen'".into()),
    };
    let mut game = Game::new(pos);
    for uci in moves {
        let m = game
            .parse_move(uci)
            .ok_or_else(|| format!("illegal move '{uci}'"))?;
        let _ = game.make(m);
    }
    Ok(game)
}

#[derive(Default)]
struct Go {
    depth: Option<u32>,
    nodes: Option<u64>,
    infinite: bool,
    clock: Clock,
}

/// Parses what follows `go`.
fn parse_go(args: &[&str]) -> Result<Go, String> {
    let mut go = Go::default();
    let mut words = args.iter();
    while let Some(&word) = words.next() {
        if word == "infinite" {
            go.infinite = true;
            continue;
        }
        let value: i64 = words
            .next()
            .and_then(|v| v.parse().ok())
            .ok_or_else(|| format!("'{word}' needs a number"))?;
        // Some programs send negative clocks when a side has overstepped.
        let value = value.max(0) as u64;
        let time = Duration::from_millis(value);
        let small = u32::try_from(value).unwrap_or(u32::MAX);
        match word {
            "depth" => go.depth = Some(small),
            "nodes" => go.nodes = Some(value),
            "movetime" => go.clock.move_time = Some(time),
            "wtime" => go.clock.time[0] = Some(time),
            "btime" => go.clock.time[1] = Some(time),
            "winc" => go.clock.increment[0] = time,
            "binc" => go.clock.increment[1] = time,
            "movestogo" => go.clock.moves_to_go = Some(small),
            _ => return Err(format!("'{word}' is not supported")),
        }
    }
    let clock = &go.clock;
    if go.depth.is_none()
        && go.nodes.is_none()
        && clock.move_time.is_none()
        && clock.time == [None; 2]
    {
        go.infinite = true;
    }
    Ok(go)
}
