//! Training positions in the 32-byte "bulletformat" layout, which network
//! trainers read directly.
//!
//! Everything is seen from the side to move: if that is Black, the board is
//! turned upside down and the colours are swapped.
//!
//! | Bytes | Content |
//! |---|---|
//! | 0-7 | occupied squares, a1 = bit 0 |
//! | 8-23 | one nibble per piece in square order, low first: type, plus 8 if the opponent's |
//! | 24-25 | search score in centipawns |
//! | 26 | result: 0 loss, 1 draw, 2 win |
//! | 27 | own king's square |
//! | 28 | opponent's king's square, seen from the opponent's side |
//! | 29-31 | zero |

use crate::position::Position;
use crate::types::{Color, PieceType};

pub const RECORD_BYTES: usize = 32;
const RESULT: usize = 26;

/// How a game ended for one side.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GameResult {
    Loss = 0,
    Draw = 1,
    Win = 2,
}

/// Packs a position and its score for the side to move. The result is filled
/// in with `set_result` once the game is over.
pub fn pack(pos: &Position, score: i16) -> [u8; RECORD_BYTES] {
    let us = pos.side_to_move();
    let flip = if us == Color::White { 0 } else { 56 };
    let mut pieces = [None; 64];
    for color in [Color::White, Color::Black] {
        for kind in PieceType::ALL {
            for sq in pos.pieces(color, kind) {
                let theirs = if color == us { 0 } else { 8 };
                pieces[sq.index() ^ flip] = Some(kind.index() as u8 | theirs);
            }
        }
    }
    let mut out = [0; RECORD_BYTES];
    let mut occupied = 0u64;
    let found = pieces.iter().enumerate();
    for (n, (sq, piece)) in found.filter_map(|(sq, p)| Some((sq, (*p)?))).enumerate() {
        occupied |= 1 << sq;
        out[8 + n / 2] |= piece << (4 * (n % 2));
    }
    out[..8].copy_from_slice(&occupied.to_le_bytes());
    out[24..26].copy_from_slice(&score.to_le_bytes());
    out[27] = (pos.king(us).index() ^ flip) as u8;
    out[28] = (pos.king(us.flip()).index() ^ flip ^ 56) as u8;
    out
}

pub fn set_result(record: &mut [u8; RECORD_BYTES], result: GameResult) {
    record[RESULT] = result as u8;
}

/// The position in FEN, with the side to move always White.
pub fn fen(record: &[u8; RECORD_BYTES]) -> String {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Unpacks into a board of FEN letters, own pieces in capitals.
    fn board(record: &[u8; RECORD_BYTES]) -> String {
        let occupied = u64::from_le_bytes(record[..8].try_into().unwrap());
        let mut n = 0;
        (0..64)
            .map(|sq| {
                if occupied >> sq & 1 == 0 {
                    return '.';
                }
                let piece = record[8 + n / 2] >> (4 * (n % 2)) & 15;
                n += 1;
                b"PNBRQK..pnbrqk"[usize::from(piece)] as char
            })
            .collect()
    }

    #[test]
    fn packs_from_the_side_to_move() {
        let white: Position = "4k3/8/8/8/8/2n5/P7/R3K3 w - - 0 1".parse().unwrap();
        let mut record = pack(&white, -300);
        set_result(&mut record, GameResult::Win);
        let rows = [
            "R...K...", "P.......", "..n.....", "........", "........", "........", "........",
            "....k...",
        ];
        assert_eq!(board(&record), rows.concat());
        assert_eq!(record[24..], [0xd4, 0xfe, 2, 4, 4, 0, 0, 0]);

        // The same position with colours and board turned round.
        let black: Position = "r3k3/p7/2N5/8/8/8/8/4K3 b - - 0 1".parse().unwrap();
        assert_eq!(pack(&black, -300)[..26], record[..26]);
    }

    #[test]
    fn packs_a_full_board() {
        let record = pack(&Position::startpos(), 0);
        let empty = ".".repeat(32);
        assert_eq!(
            board(&record),
            format!("RNBQKBNRPPPPPPPP{empty}pppppppprnbqkbnr")
        );
    }
}
