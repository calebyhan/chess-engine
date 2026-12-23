//! Measures how well the built-in network predicts self-play positions, with
//! the same error the trainer reports.
//!
//! Usage: netloss <data file>...
//!
//! Give it positions the network was not trained on. A network that does worse
//! there than on its training data has learnt that data by heart.

use chess_engine::data::RECORD_BYTES;
use chess_engine::network::evaluate;
use chess_engine::position::Position;
use std::process::ExitCode;

/// Centipawns that the trainer takes as 1.0 before the sigmoid.
const SCALE: f64 = 400.0;
/// How far the trainer's target leans towards the game's result.
const RESULT_SHARE: f64 = 0.3;

/// The position in FEN, with the side to move always White.
fn fen(record: &[u8; RECORD_BYTES]) -> String {
    let occupied = u64::from_le_bytes(record[..8].try_into().unwrap());
    let piece_on = |sq: usize| {
        if occupied >> sq & 1 == 0 {
            return '1';
        }
        let n = (occupied & ((1 << sq) - 1)).count_ones() as usize;
        let piece = record[8 + n / 2] >> (4 * (n % 2)) & 15;
        b"PNBRQK??pnbrqk"[usize::from(piece)] as char
    };
    let ranks: Vec<String> = (0..8)
        .rev()
        .map(|rank| (0..8).map(|file| piece_on(8 * rank + file)).collect())
        .collect();
    format!("{} w - - 0 1", ranks.join("/"))
}

fn run(paths: &[String]) -> Result<(), String> {
    let sigmoid = |score: f64| 1.0 / (1.0 + (-score / SCALE).exp());
    let (mut error, mut count) = (0.0, 0u64);
    for path in paths {
        let data = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
        let (records, rest) = data.as_chunks::<RECORD_BYTES>();
        if !rest.is_empty() {
            return Err(format!("{path} is cut off mid-record"));
        }
        for record in records {
            let position: Position = fen(record).parse().map_err(|e| format!("{path}: {e}"))?;
            let score = f64::from(i16::from_le_bytes([record[24], record[25]]));
            let result = f64::from(record[26]) / 2.0;
            let target = (1.0 - RESULT_SHARE) * sigmoid(score) + RESULT_SHARE * result;
            error += (sigmoid(f64::from(evaluate(&position))) - target).powi(2);
            count += 1;
        }
    }
    println!("{:.6} over {count} positions", error / count as f64);
    Ok(())
}

fn main() -> ExitCode {
    let paths: Vec<String> = std::env::args().skip(1).collect();
    if paths.is_empty() {
        eprintln!("Usage: netloss <data file>...");
        return ExitCode::FAILURE;
    }
    match run(&paths) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
