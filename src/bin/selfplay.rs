//! Plays the engine against itself over UCI and checks how it behaves: no
//! crashes, hangs, illegal moves or losses on time. It says nothing about
//! strength.
//!
//! Usage: selfplay [games] [at once] [base ms] [increment ms] [seed]

use chess_engine::game::{Game, Outcome};
use chess_engine::position::Position;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, ExitCode, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};

const OPENING_PLIES: u32 = 8;
/// How long past its clock an engine may run before it counts as hung.
const HANG: Duration = Duration::from_secs(5);

struct Engine {
    child: Child,
    input: ChildStdin,
    lines: Receiver<String>,
}

impl Engine {
    fn start() -> Result<Engine, String> {
        let name = format!("chess-engine{}", std::env::consts::EXE_SUFFIX);
        let path = std::env::current_exe()
            .map_err(|e| e.to_string())?
            .with_file_name(name);
        let mut child = Command::new(&path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| format!("could not start {}: {e}", path.display()))?;
        let input = child.stdin.take().expect("stdin is piped");
        let output = child.stdout.take().expect("stdout is piped");
        let (sender, lines) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                if sender.send(line).is_err() {
                    break;
                }
            }
        });
        let mut engine = Engine {
            child,
            input,
            lines,
        };
        engine.send("uci")?;
        engine.wait_for("uciok", HANG, |_| Ok(()))?;
        engine.ready()?;
        Ok(engine)
    }

    fn send(&mut self, line: &str) -> Result<(), String> {
        writeln!(self.input, "{line}").map_err(|_| "crash: input closed".to_string())
    }

    /// Reads until a line starting with `prefix`, passing the others to `check`.
    fn wait_for(
        &mut self,
        prefix: &str,
        limit: Duration,
        mut check: impl FnMut(&str) -> Result<(), String>,
    ) -> Result<String, String> {
        let start = Instant::now();
        loop {
            match self
                .lines
                .recv_timeout(limit.saturating_sub(start.elapsed()))
            {
                Ok(line) if line.starts_with(prefix) => return Ok(line),
                Ok(line) => check(&line)?,
                Err(RecvTimeoutError::Timeout) => return Err(format!("hang: no {prefix}")),
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(format!("crash: {:?}", self.child.wait()));
                }
            }
        }
    }

    fn ready(&mut self) -> Result<(), String> {
        self.send("isready")?;
        self.wait_for("readyok", HANG, |_| Ok(())).map(|_| ())
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.send("quit");
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(1) {
            if matches!(self.child.try_wait(), Ok(Some(_))) {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[derive(Clone, Copy)]
struct TimeControl {
    base: Duration,
    increment: Duration,
}

struct Finished {
    result: String,
    plies: u64,
    /// The least time either side had left after a move, before the increment.
    lowest_clock: Duration,
}

/// Random legal moves from the start, different for each seed.
fn opening(mut seed: u64) -> (Game, Vec<String>) {
    loop {
        let mut game = Game::new(Position::startpos());
        let mut moves = Vec::new();
        for _ in 0..OPENING_PLIES {
            if game.outcome().is_some() {
                break;
            }
            seed = seed
                .wrapping_mul(0x5851_f42d_4c95_7f2d)
                .wrapping_add(0x1405_7b7e_f767_814f);
            let legal = game.position().legal_moves();
            let m = legal[(seed >> 33) as usize % legal.len()];
            moves.push(m.to_string());
            let _ = game.make(m);
        }
        if game.outcome().is_none() {
            return (game, moves);
        }
    }
}

/// Every move of a reported line must be legal.
fn check_info(line: &str, game: &Game) -> Result<(), String> {
    if line.starts_with("info string") {
        return Err(format!("complaint: {line}"));
    }
    let Some((_, pv)) = line.split_once(" pv ") else {
        return Ok(());
    };
    let mut game = game.clone();
    for uci in pv.split_whitespace() {
        let m = game
            .parse_move(uci)
            .ok_or_else(|| format!("illegal pv move: {uci} in '{line}'"))?;
        let _ = game.make(m);
    }
    Ok(())
}

fn play(engines: &mut [Engine; 2], seed: u64, tc: TimeControl) -> Result<Finished, String> {
    let (mut game, mut moves) = opening(seed);
    for engine in engines.iter_mut() {
        engine.send("ucinewgame")?;
        engine.ready()?;
    }
    let mut clocks = [tc.base; 2];
    let mut lowest_clock = tc.base;
    let fail = |what: String, moves: &[String]| {
        Err(format!(
            "{what}; position startpos moves {}",
            moves.join(" ")
        ))
    };
    loop {
        let side = game.position().side_to_move().index();
        if let Some(outcome) = game.outcome() {
            let result = match outcome {
                Outcome::Checkmate => ["black mates", "white mates"][side].to_string(),
                draw => format!("draw, {draw:?}"),
            };
            return Ok(Finished {
                result,
                plies: moves.len() as u64,
                lowest_clock,
            });
        }
        let engine = &mut engines[side];
        engine.send(&format!("position startpos moves {}", moves.join(" ")))?;
        let start = Instant::now();
        engine.send(&format!(
            "go wtime {} btime {} winc {2} binc {2}",
            clocks[0].as_millis(),
            clocks[1].as_millis(),
            tc.increment.as_millis()
        ))?;
        let answer = engine.wait_for("bestmove", clocks[side] + HANG, |l| check_info(l, &game));
        let used = start.elapsed();
        let answer = match answer {
            Ok(a) => a,
            Err(e) => return fail(e, &moves),
        };
        if used > clocks[side] {
            let had = clocks[side];
            return fail(format!("time loss: used {used:?} of {had:?}"), &moves);
        }
        clocks[side] -= used;
        lowest_clock = lowest_clock.min(clocks[side]);
        clocks[side] += tc.increment;

        let uci = answer.split_whitespace().nth(1).unwrap_or("");
        let Some(m) = game.parse_move(uci) else {
            return fail(format!("illegal move: '{answer}'"), &moves);
        };
        moves.push(uci.to_string());
        let _ = game.make(m);
    }
}

#[derive(Default)]
struct Tally {
    results: BTreeMap<String, u64>,
    failures: Vec<String>,
    plies: u64,
    lowest_clock: Option<Duration>,
}

fn main() -> ExitCode {
    let args: Vec<u64> = match std::env::args().skip(1).map(|a| a.parse()).collect() {
        Ok(args) => args,
        Err(_) => {
            eprintln!("Usage: selfplay [games] [at once] [base ms] [increment ms] [seed]");
            return ExitCode::FAILURE;
        }
    };
    let arg = |i: usize, default| args.get(i).copied().unwrap_or(default);
    let (games, at_once, seed) = (arg(0, 100), arg(1, 6), arg(4, 1));
    let tc = TimeControl {
        base: Duration::from_millis(arg(2, 1000)),
        increment: Duration::from_millis(arg(3, 10)),
    };

    let start = Instant::now();
    let next = AtomicU64::new(0);
    let tally = Mutex::new(Tally::default());
    std::thread::scope(|scope| {
        for _ in 0..at_once {
            scope.spawn(|| {
                let mut engines = None;
                loop {
                    let number = next.fetch_add(1, Ordering::Relaxed);
                    if number >= games {
                        break;
                    }
                    let mut attempt = || {
                        let pair = match engines.take() {
                            Some(pair) => pair,
                            None => [Engine::start()?, Engine::start()?],
                        };
                        // Kept for the next game only if this one goes well.
                        let pair = engines.insert(pair);
                        let mixed = (seed << 32 | number).wrapping_mul(0x9e37_79b9_7f4a_7c15);
                        play(pair, mixed, tc)
                    };
                    let outcome: Result<Finished, String> = attempt();
                    let mut tally = tally.lock().unwrap();
                    match outcome {
                        Ok(f) => {
                            *tally.results.entry(f.result).or_default() += 1;
                            tally.plies += f.plies;
                            let lowest = tally.lowest_clock.unwrap_or(f.lowest_clock);
                            tally.lowest_clock = Some(lowest.min(f.lowest_clock));
                        }
                        Err(e) => {
                            println!("FAILED game {number}: {e}");
                            tally.failures.push(e);
                            engines = None;
                        }
                    }
                }
            });
        }
    });

    let tally = tally.into_inner().unwrap();
    let finished: u64 = tally.results.values().sum();
    println!(
        "{finished} of {games} games finished cleanly, {} failed, {:.0} s",
        tally.failures.len(),
        start.elapsed().as_secs_f64()
    );
    for (result, count) in &tally.results {
        println!("  {count:5}  {result}");
    }
    println!(
        "average length {:.0} plies, lowest clock {:?}",
        tally.plies as f64 / finished.max(1) as f64,
        tally.lowest_clock.unwrap_or_default()
    );
    if finished == games {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
