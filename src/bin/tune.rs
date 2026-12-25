//! Tunes the numbers in `tune.rs` by self-play, with the method called SPSA.
//!
//! Usage: tune <folder> <task> <tasks> <threads> <hours> <nodes> <seed>
//!
//! Every pair of games moves all numbers a little at random, up in one engine and
//! down in the other, and then steps towards the winner. Good changes add up over
//! many games, and the random rest cancels out.
//!
//! Several tasks work side by side and share a folder. Each keeps its own
//! numbers. Every few minutes all of them move to the average.

use chess_engine::game::{Game, Outcome};
use chess_engine::position::Position;
use chess_engine::search::{Limits, STACK_BYTES, search};
use chess_engine::table::Table;
use chess_engine::tune::PARAMETERS;
use chess_engine::types::Color;
use std::fmt::Write;
use std::fs;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

const TABLE_MEGABYTES: usize = 8;
const OPENING_PLIES: u64 = 8;
const MAX_OPENING_SCORE: i32 = 150;
/// Both sides agreeing on this for this many plies ends the game.
const WON: (i32, u32) = (900, 6);
const DRAWN: (i32, u32) = (8, 12);
/// Draws are agreed only after this many plies.
const DRAW_FROM: usize = 80;
const MAX_PLIES: usize = 400;

/// The step at the end is this share of the perturbation for each point won. It is
/// multiplied by the number of tasks, because their average divides it again.
const STEP: f64 = 0.004;
/// Usual constants of the method.
const ALPHA: f64 = 0.602;
const GAMMA: f64 = 0.101;
/// The perturbation at the end, as a share of a number's range.
const NUDGE: f64 = 0.05;
const ROUND: Duration = Duration::from_secs(180);

struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ z >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ z >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ z >> 31
    }

    /// From 0 up to 1.
    fn fraction(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn opening(random: &mut Random) -> Game {
    loop {
        let mut game = Game::new(Position::startpos());
        for _ in 0..OPENING_PLIES + (random.next() >> 63) {
            let legal = game.position().legal_moves();
            if legal.is_empty() {
                break;
            }
            let _ = game.make(legal[(random.next() % legal.len() as u64) as usize]);
        }
        if game.outcome().is_none() {
            return game;
        }
    }
}

struct Side {
    values: Vec<i32>,
    table: Table,
}

/// White's result, 1, 0 or -1. Nothing if the opening was lopsided.
fn play(start: &Game, white: &mut Side, black: &mut Side, nodes: u64) -> Option<i32> {
    let mut game = start.clone();
    white.table.clear();
    black.table.clear();
    let limits = Limits {
        nodes: Some(nodes),
        ..Limits::default()
    };
    let stop = AtomicBool::new(false);
    let (mut won, mut level) = (0i32, 0);
    for ply in 0..MAX_PLIES {
        let color = game.position().side_to_move();
        let sign = if color == Color::White { 1 } else { -1 };
        match game.outcome() {
            Some(Outcome::Checkmate) => return Some(-sign),
            Some(_) => return Some(0),
            None => {}
        }
        let side = if color == Color::White {
            &mut *white
        } else {
            &mut *black
        };
        chess_engine::tune::set(&side.values);
        side.table.start_search();
        let now = Instant::now();
        let found = search(game.clone(), limits, &side.table, now, &stop, &mut |_| {});
        if ply == 0 && found.score.abs() > MAX_OPENING_SCORE {
            return None;
        }
        let score = found.score * sign;
        won = match score {
            s if s >= WON.0 => won.max(0) + 1,
            s if s <= -WON.0 => won.min(0) - 1,
            _ => 0,
        };
        if won.unsigned_abs() >= WON.1 {
            return Some(won.signum());
        }
        level = if score.abs() <= DRAWN.0 { level + 1 } else { 0 };
        if ply >= DRAW_FROM && level >= DRAWN.1 {
            return Some(0);
        }
        let _ = game.make(found.best.expect("the game is not over"));
    }
    Some(0)
}

fn read(path: &Path) -> Option<Vec<f64>> {
    let text = fs::read_to_string(path).ok()?;
    let values: Vec<f64> = text.lines().filter_map(|l| l.parse().ok()).collect();
    (values.len() == PARAMETERS.len()).then_some(values)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [folder, task, tasks, threads, hours, nodes, seed] = &args[..] else {
        panic!("Usage: tune <folder> <task> <tasks> <threads> <hours> <nodes> <seed>");
    };
    let folder = Path::new(folder);
    let number = |s: &String| s.parse::<u64>().expect("a whole number");
    let (task, tasks, threads) = (number(task), number(tasks), number(threads));
    let (nodes, seed) = (number(nodes), number(seed));
    let total = Duration::from_secs_f64(hours.parse::<f64>().expect("hours") * 3600.0);

    let shared = Mutex::new(PARAMETERS.map(|p| f64::from(p.value)).to_vec());
    let pairs = AtomicU64::new(0);
    let points = AtomicU64::new(0);
    let start = Instant::now();
    let worker = |n: u64| {
        let mut random = Random(Random(seed << 24 | task << 12 | n).next());
        let mut sides = [0; 2].map(|_| Side {
            values: vec![0; PARAMETERS.len()],
            table: Table::new(TABLE_MEGABYTES),
        });
        while start.elapsed() < total {
            let done = start.elapsed().as_secs_f64() / total.as_secs_f64();
            // The schedule needs the number of pairs, so guess it from the speed.
            let played = pairs.load(Ordering::Relaxed) as f64;
            let expected = if done > 0.005 {
                played / done
            } else {
                10_000.0
            }
            .max(1_000.0);
            let now = (done * expected).max(1.0);
            let shrink = (expected / now).powf(GAMMA);
            let step =
                STEP * tasks as f64 * ((expected * 1.1) / (expected * 0.1 + now)).powf(ALPHA)
                    / (shrink * shrink);
            let centre = shared.lock().unwrap().clone();
            let mut nudges = vec![0.0; centre.len()];
            for (i, p) in PARAMETERS.iter().enumerate() {
                let size = f64::from(p.high - p.low) * NUDGE * shrink;
                nudges[i] = if random.next() >> 63 == 0 {
                    size
                } else {
                    -size
                };
                // Rounded up or down at random, so that small steps still count.
                let extra = random.fraction();
                for (side, sign) in sides.iter_mut().zip([1.0, -1.0]) {
                    let value = (centre[i] + sign * nudges[i] + extra).floor() as i32;
                    side.values[i] = value.clamp(p.low, p.high);
                }
            }
            let game = opening(&mut random);
            let [up, down] = &mut sides;
            let Some(first) = play(&game, up, down, nodes) else {
                continue;
            };
            let Some(second) = play(&game, down, up, nodes) else {
                continue;
            };
            let won = f64::from(first - second);
            let mut values = shared.lock().unwrap();
            for ((value, nudge), p) in values.iter_mut().zip(&nudges).zip(&PARAMETERS) {
                *value = (*value + step * won * nudge).clamp(p.low.into(), p.high.into());
            }
            drop(values);
            pairs.fetch_add(1, Ordering::Relaxed);
            points.fetch_add((first - second).unsigned_abs().into(), Ordering::Relaxed);
        }
    };
    std::thread::scope(|scope| {
        let worker = &worker;
        for n in 0..threads {
            std::thread::Builder::new()
                .stack_size(STACK_BYTES)
                .spawn_scoped(scope, move || worker(n))
                .expect("could not start a thread");
        }
        let mut round = 0;
        while start.elapsed() < total {
            round += 1;
            std::thread::sleep((ROUND * round).min(total).saturating_sub(start.elapsed()));
            let mine = shared.lock().unwrap().clone();
            let text: String = mine.iter().fold(String::new(), |mut text, v| {
                let _ = writeln!(text, "{v}");
                text
            });
            let path = |task| folder.join(format!("round-{round}-task-{task}.txt"));
            fs::write(path(task), text).expect("could not write");
            // Wait for the others, but not for ever.
            let asked = Instant::now();
            let mut all = Vec::new();
            while all.len() < tasks as usize && asked.elapsed() < Duration::from_secs(90) {
                std::thread::sleep(Duration::from_secs(2));
                all = (1..=tasks).filter_map(|t| read(&path(t))).collect();
            }
            let count = all.len() as f64;
            let average = |i: usize| all.iter().map(|v| v[i]).sum::<f64>() / count;
            let mut values = shared.lock().unwrap();
            println!(
                "round {round}: {} pairs, {} points, {count} tasks",
                pairs.load(Ordering::Relaxed),
                points.load(Ordering::Relaxed)
            );
            for (i, p) in PARAMETERS.iter().enumerate() {
                values[i] += average(i) - mine[i];
                println!("  {} {:.1} (was {})", p.name, average(i), p.value);
            }
        }
    });
    println!("finished");
}
