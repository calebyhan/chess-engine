//! Legal move generation. Checks and pins are worked out first, so every move
//! generated is legal and none has to be tried on the board.

use crate::attacks;
use crate::bitboard::Bitboard;
use crate::position::Position;
use crate::types::{CastlingRights, Color, Move, PieceType, Square};
use std::ops::{Deref, DerefMut};

/// No position reachable in a game has more than 218 legal moves, and FEN parsing
/// rejects impossible piece sets.
pub const MAX_MOVES: usize = 256;

/// A fixed-size list of moves.
pub struct MoveList {
    moves: [Move; MAX_MOVES],
    len: usize,
}

impl MoveList {
    #[inline(always)]
    pub fn new() -> MoveList {
        MoveList {
            moves: [Move::NULL; MAX_MOVES],
            len: 0,
        }
    }

    #[inline(always)]
    fn push(&mut self, m: Move) {
        self.moves[self.len] = m;
        self.len += 1;
    }
}

impl Default for MoveList {
    fn default() -> Self {
        MoveList::new()
    }
}

impl Deref for MoveList {
    type Target = [Move];

    #[inline(always)]
    fn deref(&self) -> &[Move] {
        &self.moves[..self.len]
    }
}

impl DerefMut for MoveList {
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut [Move] {
        &mut self.moves[..self.len]
    }
}

impl Position {
    /// Every legal move for the side to move.
    pub fn legal_moves(&self) -> MoveList {
        let mut list = MoveList::new();
        Generator::<false>::new(self).run(&mut list);
        list
    }

    /// The legal moves that change material: captures and promotions.
    pub fn forcing_moves(&self) -> MoveList {
        let mut list = MoveList::new();
        Generator::<true>::new(self).run(&mut list);
        list
    }
}

/// With `FORCING`, only captures and promotions are generated.
struct Generator<'a, const FORCING: bool> {
    pos: &'a Position,
    us: Color,
    them: Color,
    king: Square,
    occupied: Bitboard,
    enemies: Bitboard,
    checkers: Bitboard,
    /// Our pieces that may only move along the line through our king.
    pinned: Bitboard,
    /// Where a piece other than the king may land: anywhere when not in check,
    /// otherwise only on the checker or between it and the king.
    allowed: Bitboard,
}

impl<'a, const FORCING: bool> Generator<'a, FORCING> {
    #[inline(always)]
    fn new(pos: &'a Position) -> Self {
        let us = pos.side_to_move();
        let them = us.flip();
        let king = pos.king(us);
        let occupied = pos.occupied();
        let checkers = pos.checkers();

        let mut pinned = Bitboard::EMPTY;
        let snipers = attacks::rook(king, Bitboard::EMPTY) & pos.straight_sliders(them)
            | attacks::bishop(king, Bitboard::EMPTY) & pos.diagonal_sliders(them);
        for sniper in snipers {
            let blockers = attacks::between(king, sniper) & occupied;
            if !blockers.more_than_one() {
                pinned |= blockers & pos.color(us);
            }
        }

        let allowed = if checkers.is_empty() {
            Bitboard::ALL
        } else {
            checkers | attacks::between(king, checkers.first())
        };
        Generator {
            pos,
            us,
            them,
            king,
            occupied,
            enemies: pos.color(them),
            checkers,
            pinned,
            allowed,
        }
    }

    #[inline(always)]
    fn run(&self, list: &mut MoveList) {
        self.king_moves(list);
        // Only the king can answer a double check.
        if self.checkers.more_than_one() {
            return;
        }
        self.pawn_moves(list);
        self.piece_moves(list);
        if self.checkers.is_empty() && !FORCING {
            self.castling_moves(list);
        }
    }

    #[inline(always)]
    fn breaks_pin(&self, from: Square, to: Square) -> bool {
        self.pinned.contains(from) && !attacks::line(self.king, from).contains(to)
    }

    #[inline(always)]
    fn push_targets(&self, list: &mut MoveList, from: Square, targets: Bitboard) {
        for to in targets & self.enemies {
            list.push(Move::new(from, to, Move::CAPTURE));
        }
        if FORCING {
            return;
        }
        for to in targets & !self.occupied {
            list.push(Move::new(from, to, Move::QUIET));
        }
    }

    #[inline(always)]
    fn king_moves(&self, list: &mut MoveList) {
        // Lift the king off the board, or it would shield the squares behind it.
        let occupied = self.occupied ^ Bitboard::from_square(self.king);
        let mut safe = Bitboard::EMPTY;
        let wanted = if FORCING {
            self.enemies
        } else {
            !self.pos.color(self.us)
        };
        for to in attacks::king(self.king) & wanted {
            if self.pos.attackers(to, self.them, occupied).is_empty() {
                safe |= Bitboard::from_square(to);
            }
        }
        self.push_targets(list, self.king, safe);
    }

    #[inline(always)]
    fn piece_moves(&self, list: &mut MoveList) {
        // A pinned knight can never stay on the line.
        for from in self.pos.pieces(self.us, PieceType::Knight) & !self.pinned {
            self.push_targets(list, from, attacks::knight(from) & self.allowed);
        }
        for from in self.pos.diagonal_sliders(self.us) {
            self.slider_moves(list, from, attacks::bishop(from, self.occupied));
        }
        for from in self.pos.straight_sliders(self.us) {
            self.slider_moves(list, from, attacks::rook(from, self.occupied));
        }
    }

    #[inline(always)]
    fn slider_moves(&self, list: &mut MoveList, from: Square, reach: Bitboard) {
        let mut targets = reach & self.allowed;
        if self.pinned.contains(from) {
            targets &= attacks::line(self.king, from);
        }
        self.push_targets(list, from, targets);
    }

    #[inline(always)]
    fn pawn_moves(&self, list: &mut MoveList) {
        let (up, double_rank, last_rank) = match self.us {
            Color::White => (8i8, Bitboard::rank(3), Bitboard::rank(7)),
            Color::Black => (-8i8, Bitboard::rank(4), Bitboard::rank(0)),
        };
        let pawns = self.pos.pieces(self.us, PieceType::Pawn);
        let empty = !self.occupied;

        let single = pawns.shift(up) & empty;
        let double = single.shift(up) & empty & double_rank & self.allowed;
        let single = single & self.allowed;
        let targets = self.enemies & self.allowed;
        let west = (pawns & !Bitboard::FILE_A).shift(up - 1) & targets;
        let east = (pawns & !Bitboard::FILE_H).shift(up + 1) & targets;

        for (squares, delta, kind) in [
            (west, up - 1, Move::CAPTURE),
            (east, up + 1, Move::CAPTURE),
            (single, up, Move::QUIET),
        ] {
            for to in squares & last_rank {
                let from = to.offset(-delta);
                if !self.breaks_pin(from, to) {
                    for piece in (0..4).rev() {
                        list.push(Move::new(from, to, kind | Move::PROMOTION | piece));
                    }
                }
            }
            if FORCING && kind == Move::QUIET {
                continue;
            }
            for to in squares & !last_rank {
                let from = to.offset(-delta);
                if !self.breaks_pin(from, to) {
                    list.push(Move::new(from, to, kind));
                }
            }
        }
        if !FORCING {
            for to in double {
                let from = to.offset(-2 * up);
                if !self.breaks_pin(from, to) {
                    list.push(Move::new(from, to, Move::DOUBLE_PUSH));
                }
            }
        }
        if let Some(target) = self.pos.en_passant() {
            for from in attacks::pawn(self.them, target) & pawns {
                if self.pos.en_passant_is_legal(from, target) {
                    list.push(Move::new(from, target, Move::EN_PASSANT));
                }
            }
        }
    }

    #[inline(always)]
    fn castling_moves(&self, list: &mut MoveList) {
        type C = CastlingRights;
        // Right, kind, king target, square the king crosses, rook square.
        let options = match self.us {
            Color::White => [
                (
                    C::WHITE_KING,
                    Move::CASTLE_KING,
                    Square::G1,
                    Square::F1,
                    Square::H1,
                ),
                (
                    C::WHITE_QUEEN,
                    Move::CASTLE_QUEEN,
                    Square::C1,
                    Square::D1,
                    Square::A1,
                ),
            ],
            Color::Black => [
                (
                    C::BLACK_KING,
                    Move::CASTLE_KING,
                    Square::G8,
                    Square::F8,
                    Square::H8,
                ),
                (
                    C::BLACK_QUEEN,
                    Move::CASTLE_QUEEN,
                    Square::C8,
                    Square::D8,
                    Square::A8,
                ),
            ],
        };
        for (right, kind, to, crossed, rook) in options {
            if self.pos.castling().has(right)
                && (attacks::between(self.king, rook) & self.occupied).is_empty()
                && [crossed, to]
                    .into_iter()
                    .all(|sq| self.pos.attackers(sq, self.them, self.occupied).is_empty())
            {
                list.push(Move::new(self.king, to, kind));
            }
        }
    }
}
