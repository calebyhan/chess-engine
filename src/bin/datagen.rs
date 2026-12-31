//! Plays the engine against itself at a fixed number of nodes per move and
//! writes the quiet positions, with score and game result, for training.
//!
//! Usage: datagen <folder> <hours> <threads> <seed> [nodes] [handicap] [stray]
//!
//! In `handicap` percent of the games, 0 unless given, one side lacks a piece or two
//! from the start. Otherwise large leads with most pawns left hardly ever occur.
//!
//! In the first plies, `stray` percent of the moves, 0 unless given, are played at random.
//! So the positions get as odd as those that a search meets.
//!
//! Each thread appends whole games to its own file, so stopping early loses
//! nothing but the games in progress. A run is refused if its folder exists.

use chess_engine::data::{GameResult, RECORD_BYTES, pack, set_result};
use chess_engine::game::{Game, Outcome};
use chess_engine::position::Position;
use chess_engine::search::{Limits, MATE_BOUND, STACK_BYTES, search};
use chess_engine::table::Table;
use chess_engine::types::Color;
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

const DEFAULT_NODES: u64 = 5_000;
const TABLE_MEGABYTES: usize = 4;
/// Random plies at the start of a game, plus one half of the time.
const OPENING_PLIES: u64 = 8;
/// Openings that are already this lopsided teach little.
const MAX_OPENING_SCORE: i32 = 400;
/// A side this far ahead for this many plies in a row has won.
const WON_SCORE: i32 = 2_500;
const WON_PLIES: u32 = 6;
/// Random moves are played only up to this ply.
const STRAY_PLIES: usize = 100;
/// With this lead, positions before a random move count as won.
const STRAY_WON: i32 = 200;
/// Longer games are dropped.
const MAX_PLIES: usize = 600;

/// SplitMix64: a small generator with well-mixed output for any seed.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ z >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ z >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ z >> 31
    }
}

#[derive(Default)]
struct Totals {
    games: AtomicU64,
    positions: AtomicU64,
    /// White wins, draws, Black wins.
    results: [AtomicU64; 3],
}

/// Takes one piece, or two a quarter of the time, from a random side. Pawns stay.
/// Returns nothing if there is no such piece or the position would not be legal.
fn handicap(pos: &Position, random: &mut Random) -> Option<Position> {
    let fen = pos.to_string();
    let (board, rest) = fen.split_once(' ')?;
    let mut board: Vec<char> = board.chars().collect();
    let white = random.next() >> 63 == 0;
    let pieces = 1 + usize::from(random.next().is_multiple_of(4));
    for _ in 0..pieces {
        let kind = ['n', 'b', 'r', 'q'][(random.next() % 4) as usize];
        let letter = if white {
            kind.to_ascii_uppercase()
        } else {
            kind
        };
        let places: Vec<usize> = (0..board.len()).filter(|&n| board[n] == letter).collect();
        if places.is_empty() {
            return None;
        }
        board[places[(random.next() % places.len() as u64) as usize]] = '1';
    }
    // Without castling, as its rook may be the piece that is gone.
    let mut rest: Vec<&str> = rest.split(' ').collect();
    rest[1] = "-";
    format!("{} {}", String::from_iter(board), rest.join(" "))
        .parse()
        .ok()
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

/// Gives the records the result of a game that `winner` has won, or nobody.
fn settle(records: &mut [(Color, [u8; RECORD_BYTES])], winner: Option<Color>) {
    for (color, record) in records {
        let result = match winner {
            None => GameResult::Draw,
            Some(w) if w == *color => GameResult::Win,
            Some(_) => GameResult::Loss,
        };
        set_result(record, result);
    }
}

/// Plays one game. Returns its quiet positions and White's result, or nothing
/// if the opening was lopsided or the game too long.
fn play(
    random: &mut Random,
    nodes: u64,
    handicaps: u64,
    stray: u64,
    table: &mut Table,
) -> Option<(Vec<[u8; RECORD_BYTES]>, GameResult)> {
    let mut game = opening(random);
    // Drawing no number without handicaps keeps the games of a seed the same.
    let uneven = handicaps > 0 && random.next() % 100 < handicaps;
    if uneven {
        game = Game::new(handicap(game.position(), random)?);
    }
    table.clear();
    let limits = Limits {
        nodes: Some(nodes),
        ..Limits::default()
    };
    let stop = AtomicBool::new(false);
    let mut records = Vec::with_capacity(256);
    let mut won = (Color::White, 0);
    // The records before this one have their result already.
    let mut settled = 0;
    for ply in 0..MAX_PLIES {
        let side = game.position().side_to_move();
        let winner = match game.outcome() {
            Some(Outcome::Checkmate) => Some(Some(side.flip())),
            Some(_) => Some(None),
            None if won.1 >= WON_PLIES => Some(Some(won.0)),
            None => None,
        };
        if let Some(winner) = winner {
            settle(&mut records[settled..], winner);
            let white = match winner {
                None => GameResult::Draw,
                Some(Color::White) => GameResult::Win,
                Some(Color::Black) => GameResult::Loss,
            };
            return Some((records.into_iter().map(|r| r.1).collect(), white));
        }

        table.start_search();
        let found = search(
            game.clone(),
            limits,
            table,
            Instant::now(),
            &stop,
            &mut |_| {},
        );
        let m = found.best.expect("the game is not over");
        if ply == 0 && !uneven && found.score.abs() > MAX_OPENING_SCORE {
            return None;
        }
        let ahead = if found.score > 0 { side } else { side.flip() };
        won = match found.score.abs() >= WON_SCORE {
            true if won.0 == ahead => (ahead, won.1 + 1),
            true => (ahead, 1),
            false => (ahead, 0),
        };
        // The network judges quiet positions. In the others the score depends
        // on the move about to be played.
        let quiet = game.position().checkers().is_empty()
            && !m.is_capture()
            && m.promotion().is_none()
            && found.score.abs() < MATE_BOUND;
        if quiet {
            records.push((side, pack(game.position(), found.score as i16)));
        }
        // No number is drawn without stray moves, which keeps the games of a seed the same.
        if stray > 0 && ply < STRAY_PLIES && random.next() % 100 < stray {
            // The result will say nothing about the positions so far, but the score does.
            let winner = (found.score.abs() >= STRAY_WON).then_some(ahead);
            settle(&mut records[settled..], winner);
            settled = records.len();
            let legal = game.position().legal_moves();
            let _ = game.make(legal[(random.next() % legal.len() as u64) as usize]);
        } else {
            let _ = game.make(m);
        }
    }
    None
}

fn work(
    file: &mut File,
    seed: u64,
    nodes: u64,
    handicaps: u64,
    stray: u64,
    end: Instant,
    totals: &Totals,
) {
    let mut table = Table::new(TABLE_MEGABYTES);
    let mut random = Random(seed);
    while Instant::now() < end {
        let Some((records, white)) = play(&mut random, nodes, handicaps, stray, &mut table) else {
            continue;
        };
        file.write_all(records.as_flattened())
            .expect("could not write positions");
        totals.games.fetch_add(1, Ordering::Relaxed);
        totals
            .positions
            .fetch_add(records.len() as u64, Ordering::Relaxed);
        totals.results[2 - white as usize].fetch_add(1, Ordering::Relaxed);
    }
}

fn run(args: &[String]) -> Result<(), String> {
    const USAGE: &str =
        "Usage: datagen <folder> <hours> <threads> <seed> [nodes] [handicap] [stray]";
    let [folder, hours, threads, seed, rest @ ..] = args else {
        return Err(USAGE.into());
    };
    let folder = Path::new(folder);
    let hours: f64 = hours.parse().map_err(|_| USAGE)?;
    let threads: u64 = threads.parse().map_err(|_| USAGE)?;
    let seed: u64 = seed.parse().map_err(|_| USAGE)?;
    if rest.len() > 3 {
        return Err(USAGE.into());
    }
    let number = |n: usize, default| {
        rest.get(n)
            .map_or(Ok(default), |s| s.parse().map_err(|_| USAGE))
    };
    let (nodes, handicaps, stray) = (number(0, DEFAULT_NODES)?, number(1, 0)?, number(2, 0)?);
    if let Some(parent) = folder.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::create_dir(folder).map_err(|e| format!("{}: {e}", folder.display()))?;

    let settings = format!(
        "bench {}\nnodes per move {nodes}\nthreads {threads}\nseed {seed}\nhours {hours}\n\
         opening plies {OPENING_PLIES} or one more, dropped above {MAX_OPENING_SCORE}\n\
         games with a piece or two missing {handicaps}%, never dropped for the score\n\
         random moves up to ply {STRAY_PLIES} {stray}%\n\
         won at {WON_SCORE} for {WON_PLIES} plies, dropped after {MAX_PLIES} plies\n\
         kept: not in check, best move no capture or promotion, no mate score\n",
        chess_engine::bench::bench(chess_engine::bench::DEFAULT_DEPTH).0
    );
    fs::write(folder.join("settings.txt"), &settings).map_err(|e| e.to_string())?;
    print!("{settings}");

    let totals = Totals::default();
    let start = Instant::now();
    let end = start + Duration::from_secs_f64(hours * 3600.0);
    let report = || {
        let load = |n: &AtomicU64| n.load(Ordering::Relaxed);
        let positions = load(&totals.positions);
        let [white, draws, black] = &totals.results;
        let line = format!(
            "{:.0} s: {} games, {positions} positions, {:.0} per second, white {} draw {} black {}\n",
            start.elapsed().as_secs_f64(),
            load(&totals.games),
            positions as f64 / start.elapsed().as_secs_f64(),
            load(white),
            load(draws),
            load(black),
        );
        print!("{line}");
        let _ = fs::write(folder.join("progress.txt"), line);
    };
    std::thread::scope(|scope| -> Result<(), String> {
        let mut workers = Vec::new();
        for n in 0..threads {
            let path = folder.join(format!("part-{n:02}.bin"));
            let mut file = File::create_new(&path).map_err(|e| e.to_string())?;
            let totals = &totals;
            let worker = std::thread::Builder::new()
                .stack_size(STACK_BYTES)
                .spawn_scoped(scope, move || {
                    // Far apart, so that no two threads share random numbers.
                    let seed = Random(seed << 16 | n).next();
                    work(&mut file, seed, nodes, handicaps, stray, end, totals);
                })
                .map_err(|e| e.to_string())?;
            workers.push(worker);
        }
        let mut last = Instant::now();
        while !workers.iter().all(|w| w.is_finished()) {
            std::thread::sleep(Duration::from_millis(500));
            if last.elapsed() >= Duration::from_secs(60) {
                report();
                last = Instant::now();
            }
        }
        Ok(())
    })?;
    report();
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chess_engine::types::PieceType;

    #[test]
    fn handicaps_take_pieces_from_one_side_only() {
        let mut random = Random(1);
        let start = Position::startpos();
        let mut taken = [0; 3];
        for _ in 0..1_000 {
            let pos = handicap(&start, &mut random).unwrap_or(start.clone());
            let lost = [Color::White, Color::Black].map(|c| 16 - pos.color(c).count());
            assert!(lost[0] == 0 || lost[1] == 0, "{pos}");
            taken[(lost[0] + lost[1]) as usize] += 1;
            for color in [Color::White, Color::Black] {
                assert_eq!(pos.pieces(color, PieceType::Pawn).count(), 8, "{pos}");
            }
        }
        // Two queens cannot be taken, which is one try in 64.
        assert!(
            taken[0] < 40 && taken[1] > 650 && taken[2] > 150,
            "{taken:?}"
        );
    }
}
