//! A position together with the history needed to detect draws.

use crate::attacks;
use crate::bitboard::Bitboard;
use crate::position::{Position, Undo};
use crate::types::{Color, Move, PieceType, Square};
use crate::zobrist;
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    Checkmate,
    Stalemate,
    FiftyMoves,
    Repetition,
    InsufficientMaterial,
}

/// Every move of a piece other than a pawn between two squares of an empty board,
/// found by how it changes the hash. Going there and back changes it alike.
struct Shuffles(Vec<(u64, Square, Square)>);

static SHUFFLES: LazyLock<Shuffles> = LazyLock::new(Shuffles::new);

impl Shuffles {
    /// Over twice the number of moves, 3,668, so that most lookups end at once.
    const SLOTS: usize = 1 << 13;

    fn new() -> Shuffles {
        // No change of the hash is zero, so zero marks a free slot.
        let mut slots = vec![(0, Square::A1, Square::A1); Self::SLOTS];
        for color in [Color::White, Color::Black] {
            for kind in [
                PieceType::Knight,
                PieceType::Bishop,
                PieceType::Rook,
                PieceType::Queen,
                PieceType::King,
            ] {
                for from in (0..64).map(Square::new) {
                    let reach = match kind {
                        PieceType::Knight => attacks::knight(from),
                        PieceType::Bishop => attacks::bishop(from, Bitboard::EMPTY),
                        PieceType::Rook => attacks::rook(from, Bitboard::EMPTY),
                        PieceType::Queen => attacks::queen(from, Bitboard::EMPTY),
                        _ => attacks::king(from),
                    };
                    for to in reach.filter(|to| to.index() > from.index()) {
                        let change = zobrist::piece(color, kind, from)
                            ^ zobrist::piece(color, kind, to)
                            ^ zobrist::black_to_move();
                        let mut i = change as usize % Self::SLOTS;
                        while slots[i].0 != 0 {
                            i = (i + 1) % Self::SLOTS;
                        }
                        slots[i] = (change, from, to);
                    }
                }
            }
        }
        Shuffles(slots)
    }

    #[inline]
    fn find(&self, change: u64) -> Option<(Square, Square)> {
        let mut i = change as usize % Self::SLOTS;
        loop {
            let (key, from, to) = self.0[i];
            if key == change {
                return Some((from, to));
            }
            if key == 0 {
                return None;
            }
            i = (i + 1) % Self::SLOTS;
        }
    }
}

#[derive(Clone)]
pub struct Game {
    pos: Position,
    /// Hash of every earlier position, oldest first.
    earlier: Vec<u64>,
}

impl Game {
    pub fn new(pos: Position) -> Game {
        Game {
            pos,
            earlier: Vec::with_capacity(1024),
        }
    }

    #[inline(always)]
    pub fn position(&self) -> &Position {
        &self.pos
    }

    #[inline(always)]
    pub fn make(&mut self, m: Move) -> Undo {
        self.earlier.push(self.pos.hash());
        self.pos.make(m)
    }

    #[inline(always)]
    pub fn unmake(&mut self, m: Move, undo: Undo) {
        self.pos.unmake(m, undo);
        self.earlier.pop();
    }

    pub fn make_null(&mut self) -> Undo {
        self.earlier.push(self.pos.hash());
        self.pos.make_null()
    }

    pub fn unmake_null(&mut self, undo: Undo) {
        self.pos.unmake_null(undo);
        self.earlier.pop();
    }

    /// The legal move written as `uci`, such as `e2e4` or `a7a8q`.
    pub fn parse_move(&self, uci: &str) -> Option<Move> {
        let moves = self.pos.legal_moves();
        moves.iter().copied().find(|m| m.to_string() == uci)
    }

    /// How many plies ago the current position occurred before, nearest first.
    /// Captures and pawn moves cannot be reversed, so the halfmove clock bounds
    /// the search, and the same side is to move only every second ply.
    #[inline]
    fn occurrences(&self) -> impl Iterator<Item = usize> + '_ {
        let reach = usize::from(self.pos.halfmove_clock()).min(self.earlier.len());
        (4..=reach)
            .step_by(2)
            .filter(|&back| self.earlier[self.earlier.len() - back] == self.pos.hash())
    }

    /// The position has now occurred three times.
    pub fn is_threefold(&self) -> bool {
        self.occurrences().nth(1).is_some()
    }

    /// Whether to score the position as a repetition `ply` plies into a search.
    /// Coming back to a position from inside the search already counts, since
    /// whichever side wanted the repetition could do it again.
    #[inline]
    pub fn is_search_repetition(&self, ply: usize) -> bool {
        let mut seen = self.occurrences();
        match seen.next() {
            None => false,
            Some(back) => back <= ply || seen.next().is_some(),
        }
    }

    /// Whether the side to move can repeat a position at once, so that it has at
    /// least a draw. Counts the same repetitions as `is_search_repetition` does
    /// one ply later, but without making a move.
    #[inline]
    pub fn can_repeat(&self, ply: usize) -> bool {
        let last = self.earlier.len();
        let reach = usize::from(self.pos.halfmove_clock()).min(last);
        // The other side was to move an odd number of plies ago.
        for back in (3..=reach).step_by(2) {
            let target = self.earlier[last - back];
            if !self.is_one_move_away(target) {
                continue;
            }
            if back <= ply
                || (back + 2..=reach)
                    .step_by(2)
                    .any(|b| self.earlier[last - b] == target)
            {
                return true;
            }
        }
        false
    }

    /// Whether moving one piece of the side to move, without a capture, leads to
    /// the earlier position with the hash `target`. That position was legal, so
    /// the move is too.
    #[inline]
    fn is_one_move_away(&self, target: u64) -> bool {
        let Some((from, to)) = SHUFFLES.find(self.pos.hash() ^ target) else {
            return false;
        };
        let own = |sq| self.pos.color(self.pos.side_to_move()).contains(sq);
        (own(from) || own(to)) && (attacks::between(from, to) & self.pos.occupied()).is_empty()
    }

    pub fn outcome(&self) -> Option<Outcome> {
        if self.pos.legal_moves().is_empty() {
            return Some(if self.pos.checkers().is_empty() {
                Outcome::Stalemate
            } else {
                Outcome::Checkmate
            });
        }
        if self.pos.has_insufficient_material() {
            Some(Outcome::InsufficientMaterial)
        } else if self.pos.halfmove_clock() >= 100 {
            Some(Outcome::FiftyMoves)
        } else if self.is_threefold() {
            Some(Outcome::Repetition)
        } else {
            None
        }
    }
}

impl Position {
    /// Neither side can ever give mate: bare kings, one minor piece, or one
    /// bishop each on squares of the same colour.
    #[inline]
    pub fn has_insufficient_material(&self) -> bool {
        const DARK: u64 = 0xaa55_aa55_aa55_aa55;
        let count = self.occupied().count();
        if count > 4 {
            return false;
        }
        let of = |kind| self.pieces(Color::White, kind) | self.pieces(Color::Black, kind);
        let bishops = of(PieceType::Bishop);
        match count {
            2 => true,
            3 => !(bishops | of(PieceType::Knight)).is_empty(),
            _ => {
                let on_dark = (bishops.0 & DARK).count_ones();
                self.pieces(Color::White, PieceType::Bishop).count() == 1
                    && self.pieces(Color::Black, PieceType::Bishop).count() == 1
                    && on_dark != 1
            }
        }
    }
}
