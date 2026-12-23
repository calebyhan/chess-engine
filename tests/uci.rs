//! Drives the real program through its input and output.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(20);

struct Engine {
    child: Child,
    input: Option<ChildStdin>,
    lines: Receiver<String>,
}

impl Engine {
    fn start() -> Engine {
        let mut child = Command::new(env!("CARGO_BIN_EXE_chess-engine"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let input = child.stdin.take();
        let output = child.stdout.take().unwrap();
        let (sender, lines) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                let _ = sender.send(line);
            }
        });
        Engine {
            child,
            input,
            lines,
        }
    }

    fn send(&mut self, line: &str) {
        writeln!(self.input.as_mut().unwrap(), "{line}").unwrap();
    }

    /// The first line starting with `prefix`, skipping the others.
    fn expect(&self, prefix: &str) -> String {
        let start = Instant::now();
        loop {
            let left = PATIENCE.saturating_sub(start.elapsed());
            match self.lines.recv_timeout(left) {
                Ok(line) if line.starts_with(prefix) => return line,
                Ok(_) => {}
                Err(e) => panic!("waiting for '{prefix}': {e}"),
            }
        }
    }

    fn assert_exits(mut self) {
        let start = Instant::now();
        while start.elapsed() < PATIENCE {
            if let Some(status) = self.child.try_wait().unwrap() {
                assert!(status.success());
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let _ = self.child.kill();
        panic!("still running");
    }
}

#[test]
fn handshake_and_quit() {
    let mut e = Engine::start();
    e.send("uci");
    e.expect("id name ");
    e.expect("option name Hash ");
    e.expect("option name Move Overhead ");
    e.expect("option name Threads ");
    e.expect("uciok");
    e.send("setoption name Hash value 8");
    e.send("setoption name Threads value 2");
    e.send("setoption name Move Overhead value 50");
    e.send("isready");
    assert_eq!(e.lines.recv_timeout(PATIENCE).unwrap(), "readyok");
    e.send("quit");
    e.assert_exits();
}

#[test]
fn plays_from_moves_and_fens() {
    let mut e = Engine::start();
    // Black mates at once.
    e.send("position startpos moves f2f3 e7e5 g2g4");
    e.send("go depth 2");
    assert!(e.expect("info depth 1 ").contains(" score mate 1 "));
    assert_eq!(e.expect("bestmove"), "bestmove d8h4");
    // Promoting mates, so the answer does not depend on the network.
    e.send("position fen 7k/P7/7K/8/8/8/8/8 w - - 0 1");
    e.send("go depth 3");
    assert_eq!(e.expect("bestmove"), "bestmove a7a8q");
    // No legal move.
    e.send("position fen 7k/5Q2/8/8/8/8/6PK/8 b - - 0 1");
    e.send("go depth 3");
    assert_eq!(e.expect("bestmove"), "bestmove 0000");
}

#[test]
fn infinite_search_answers_only_after_stop() {
    let mut e = Engine::start();
    e.send("position startpos");
    e.send("go infinite");
    e.expect("info depth 3 ");
    // Still replies while searching.
    e.send("isready");
    e.expect("readyok");
    e.send("stop");
    e.expect("bestmove");

    // This search ends by itself, but must not answer yet.
    e.send("position fen 7k/8/8/8/8/8/8/K7 w - - 0 1");
    e.send("go infinite");
    e.expect("info depth 100 ");
    let early = e.lines.recv_timeout(Duration::from_millis(200));
    assert!(early.is_err(), "{early:?}");
    e.send("stop");
    e.expect("bestmove");
}

#[test]
fn time_limits_are_kept() {
    let mut e = Engine::start();
    e.send("isready");
    e.expect("readyok");
    // Open position, where a single quiescence search used to run for minutes.
    e.send("position fen r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1");
    for go in [
        "go movetime 100",
        "go wtime 200 btime 1",
        "go wtime 0 btime 0",
    ] {
        let start = Instant::now();
        e.send(go);
        e.expect("bestmove");
        // The margin is for a busy machine; self-play checks this tightly.
        assert!(start.elapsed() < Duration::from_millis(400), "{go}");
    }
}

#[test]
fn bad_input_is_reported_and_survived() {
    let mut e = Engine::start();
    for bad in [
        "position fen nonsense",
        "position startpos moves e2e5",
        "position",
        "go depth",
        "go sideways 3",
        "setoption name Unknown value 1",
        "setoption name Hash value lots",
        "flibble",
    ] {
        e.send(bad);
        e.expect("info string ");
    }
    e.send("");
    e.send("go depth 1");
    e.expect("bestmove");
    // Closing the input ends the program even during a search.
    e.send("go infinite");
    e.input = None;
    e.assert_exits();
}

#[test]
fn several_threads_find_a_mate_and_stop_cleanly() {
    let mut e = Engine::start();
    e.send("setoption name Threads value 4");
    for _ in 0..20 {
        e.send("ucinewgame");
        e.send("position fen 7k/8/8/8/8/8/R7/1R2K3 w - - 0 1");
        e.send("go depth 10");
        assert!(e.expect("info depth 10 ").contains(" score mate 2 "));
        e.expect("bestmove");
        e.send("go infinite");
        e.send("stop");
        e.expect("bestmove");
    }
    e.send("quit");
    e.assert_exits();
}
