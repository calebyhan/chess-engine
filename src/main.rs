use chess_engine::bench;
use chess_engine::perft::{divide, perft, perft_full};
use chess_engine::position::Position;
use chess_engine::uci;
use std::process::ExitCode;
use std::time::Instant;

const USAGE: &str = "\
Usage:
  chess-engine                        speak UCI on standard input and output
  chess-engine bench [depth]          count nodes in a fixed set of searches
  chess-engine perft <depth> [fen]    count leaf positions, counting moves at the last ply
  chess-engine full <depth> [fen]     same count, playing every move
  chess-engine divide <depth> [fen]   count below each legal move

The FEN defaults to the start position.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        uci::run();
        return ExitCode::SUCCESS;
    }
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<(), String> {
    if args[0] == "bench" && args.len() <= 2 {
        let depth = match args.get(1) {
            Some(d) => d.parse().map_err(|_| format!("bad depth '{d}'"))?,
            None => bench::DEFAULT_DEPTH,
        };
        uci::print_bench(depth);
        return Ok(());
    }
    let [command, depth, fen @ ..] = args else {
        return Err(USAGE.into());
    };
    let depth: u32 = match depth.parse() {
        Ok(d @ 1..) => d,
        _ => return Err(format!("bad depth '{depth}'\n\n{USAGE}")),
    };
    // Joined, so the FEN works with or without quotes.
    let mut pos = if fen.is_empty() {
        Position::startpos()
    } else {
        fen.join(" ")
            .parse()
            .map_err(|e: chess_engine::fen::FenError| e.to_string())?
    };
    // Build the lookup tables before the clock starts.
    pos.legal_moves();

    let start = Instant::now();
    let nodes = match command.as_str() {
        "perft" => perft(&mut pos, depth),
        "full" => perft_full(&mut pos, depth),
        "divide" => {
            let counts = divide(&mut pos, depth);
            for (m, nodes) in &counts {
                println!("{m}: {nodes}");
            }
            counts.iter().map(|c| c.1).sum()
        }
        other => return Err(format!("unknown command '{other}'\n\n{USAGE}")),
    };
    let seconds = start.elapsed().as_secs_f64();
    println!(
        "nodes {nodes}  time {seconds:.3} s  nps {:.0}",
        nodes as f64 / seconds
    );
    Ok(())
}
