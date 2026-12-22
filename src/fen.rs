//! Reading and writing positions in Forsyth-Edwards Notation.

use crate::position::Position;
use crate::types::{CastlingRights, Color, PieceType, Square};
use std::fmt;
use std::str::FromStr;

pub const START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FenError(String);

impl fmt::Display for FenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid FEN: {}", self.0)
    }
}

impl std::error::Error for FenError {}

fn err<T>(message: impl Into<String>) -> Result<T, FenError> {
    Err(FenError(message.into()))
}

/// Letter, right, king square and rook square, in FEN order.
const CASTLING: [(char, CastlingRights, Color, Square, Square); 4] = [
    (
        'K',
        CastlingRights::WHITE_KING,
        Color::White,
        Square::E1,
        Square::H1,
    ),
    (
        'Q',
        CastlingRights::WHITE_QUEEN,
        Color::White,
        Square::E1,
        Square::A1,
    ),
    (
        'k',
        CastlingRights::BLACK_KING,
        Color::Black,
        Square::E8,
        Square::H8,
    ),
    (
        'q',
        CastlingRights::BLACK_QUEEN,
        Color::Black,
        Square::E8,
        Square::A8,
    ),
];

impl Position {
    pub fn startpos() -> Position {
        START_FEN.parse().expect("the start position is valid")
    }

    fn is_piece(&self, color: Color, kind: PieceType, sq: Square) -> bool {
        self.pieces(color, kind).contains(sq)
    }

    fn parse_board(&mut self, field: &str) -> Result<(), FenError> {
        let ranks: Vec<&str> = field.split('/').collect();
        if ranks.len() != 8 {
            return err("the board needs 8 ranks");
        }
        for (rank, text) in (0..8u8).rev().zip(ranks) {
            let mut file = 0u8;
            for c in text.chars() {
                if let Some(gap @ 1..=8) = c.to_digit(10) {
                    file += gap as u8;
                } else if let Some(kind) = PieceType::from_letter(c) {
                    if file > 7 {
                        return err(format!("rank {} is too long", rank + 1));
                    }
                    let color = if c.is_ascii_uppercase() {
                        Color::White
                    } else {
                        Color::Black
                    };
                    self.put(color, kind, Square::from_coords(file, rank));
                    file += 1;
                } else {
                    return err(format!("unexpected '{c}' in the board"));
                }
                if file > 8 {
                    return err(format!("rank {} is too long", rank + 1));
                }
            }
            if file != 8 {
                return err(format!("rank {} is too short", rank + 1));
            }
        }
        Ok(())
    }

    /// Rejects piece sets no game can reach. This also keeps the number of legal
    /// moves within what a `MoveList` holds.
    fn check_material(&self) -> Result<(), FenError> {
        for color in [Color::White, Color::Black] {
            let count = |kind| self.pieces(color, kind).count();
            if count(PieceType::King) != 1 {
                return err(format!("{color:?} needs exactly one king"));
            }
            let promoted = count(PieceType::Knight).saturating_sub(2)
                + count(PieceType::Bishop).saturating_sub(2)
                + count(PieceType::Rook).saturating_sub(2)
                + count(PieceType::Queen).saturating_sub(1);
            if count(PieceType::Pawn) + promoted > 8 {
                return err(format!("{color:?} has too many pieces"));
            }
            if self
                .pieces(color, PieceType::Pawn)
                .any(|sq| matches!(sq.rank(), 0 | 7))
            {
                return err("a pawn is on the first or last rank");
            }
        }
        Ok(())
    }

    fn parse_castling(&mut self, field: &str) -> Result<(), FenError> {
        if field == "-" {
            return Ok(());
        }
        for c in field.chars() {
            let Some(&(_, right, color, king, rook)) = CASTLING.iter().find(|e| e.0 == c) else {
                return err(format!("unexpected '{c}' in the castling rights"));
            };
            if self.castling.has(right) {
                return err(format!("castling right '{c}' is repeated"));
            }
            if !self.is_piece(color, PieceType::King, king)
                || !self.is_piece(color, PieceType::Rook, rook)
            {
                return err(format!(
                    "castling right '{c}' without king and rook at home"
                ));
            }
            self.castling = self.castling.with(right);
        }
        Ok(())
    }

    /// Needs the board and side to move to be set already.
    fn parse_en_passant(&mut self, field: &str) -> Result<(), FenError> {
        if field == "-" {
            return Ok(());
        }
        let Some(target) = Square::parse(field) else {
            return err(format!("bad en passant square '{field}'"));
        };
        let (rank, back) = match self.side {
            Color::White => (5, 8),
            Color::Black => (2, -8),
        };
        // The pawn just passed over `target`, so its start square is empty too.
        if target.rank() != rank
            || self.piece_on(target).is_some()
            || self.piece_on(target.offset(back)).is_some()
            || !self.is_piece(
                self.side.flip(),
                PieceType::Pawn,
                target.en_passant_partner(),
            )
        {
            return err(format!("no pawn just moved past '{field}'"));
        }
        self.en_passant = self.usable_en_passant(target);
        Ok(())
    }
}

/// Accepts six fields, or four with the move counters left out.
impl FromStr for Position {
    type Err = FenError;

    fn from_str(fen: &str) -> Result<Position, FenError> {
        let fields: Vec<&str> = fen.split_whitespace().collect();
        if fields.len() != 4 && fields.len() != 6 {
            return err(format!("expected 4 or 6 fields, found {}", fields.len()));
        }
        let mut pos = Position::empty();
        pos.parse_board(fields[0])?;
        pos.check_material()?;
        pos.side = match fields[1] {
            "w" => Color::White,
            "b" => Color::Black,
            other => return err(format!("bad side to move '{other}'")),
        };
        let waiting = pos.side.flip();
        if !pos
            .attackers(pos.king(waiting), pos.side, pos.occupied())
            .is_empty()
        {
            return err("the side to move could capture the king");
        }
        pos.parse_castling(fields[2])?;
        pos.parse_en_passant(fields[3])?;
        if fields.len() == 6 {
            // The caps leave room to count up during a game without overflow.
            pos.halfmove_clock = match fields[4].parse() {
                Ok(n @ 0..=1000) => n,
                _ => return err(format!("bad halfmove clock '{}'", fields[4])),
            };
            pos.fullmove_number = match fields[5].parse() {
                Ok(n @ 0..=30000) => u16::max(n, 1),
                _ => return err(format!("bad move number '{}'", fields[5])),
            };
        }
        pos.hash = pos.compute_hash();
        Ok(pos)
    }
}

/// Writes FEN. The en passant square appears only if the capture is legal.
impl fmt::Display for Position {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for rank in (0..8).rev() {
            let mut gap = 0;
            for file in 0..8 {
                let sq = Square::from_coords(file, rank);
                let Some(kind) = self.piece_on(sq) else {
                    gap += 1;
                    continue;
                };
                if gap > 0 {
                    write!(f, "{gap}")?;
                    gap = 0;
                }
                let letter = kind.letter();
                if self.color_on(sq) == Some(Color::White) {
                    write!(f, "{}", letter.to_ascii_uppercase())?;
                } else {
                    write!(f, "{letter}")?;
                }
            }
            if gap > 0 {
                write!(f, "{gap}")?;
            }
            if rank > 0 {
                write!(f, "/")?;
            }
        }
        write!(f, " {} ", if self.side == Color::White { 'w' } else { 'b' })?;
        if self.castling == CastlingRights::NONE {
            write!(f, "-")?;
        }
        for (letter, right, ..) in CASTLING {
            if self.castling.has(right) {
                write!(f, "{letter}")?;
            }
        }
        match self.en_passant {
            Some(sq) => write!(f, " {sq}")?,
            None => write!(f, " -")?,
        }
        write!(f, " {} {}", self.halfmove_clock, self.fullmove_number)
    }
}
