//! The board state, with make and unmake.

use crate::attacks;
use crate::bitboard::Bitboard;
use crate::types::{CastlingRights, Color, Move, PieceType, Square};
use crate::zobrist;

/// What stands on each square: the kind's number, plus 8 for a black piece.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(align(32))]
pub struct Board(pub [u8; 64]);

impl Board {
    pub const NOTHING: u8 = 6;

    #[inline(always)]
    const fn code(color: Color, kind: PieceType) -> u8 {
        kind as u8 | (color as u8) << 3
    }

    #[inline(always)]
    const fn kind(&self, sq: Square) -> Option<PieceType> {
        match self.0[sq.index()] & 7 {
            0 => Some(PieceType::Pawn),
            1 => Some(PieceType::Knight),
            2 => Some(PieceType::Bishop),
            3 => Some(PieceType::Rook),
            4 => Some(PieceType::Queen),
            5 => Some(PieceType::King),
            _ => None,
        }
    }
}

/// A chess position. The bitboards and `board` hold the same information in two
/// forms and are always updated together.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Position {
    by_type: [Bitboard; 6],
    by_color: [Bitboard; 2],
    board: Board,
    pub(crate) side: Color,
    pub(crate) castling: CastlingRights,
    /// Set only when a legal en passant capture exists, so that two positions
    /// with the same possible moves always have the same hash.
    pub(crate) en_passant: Option<Square>,
    pub(crate) halfmove_clock: u16,
    pub(crate) fullmove_number: u16,
    pub(crate) hash: u64,
}

/// What `make` cannot recompute, needed to take the move back.
#[derive(Clone, Copy, Debug)]
#[must_use = "unmake needs this"]
pub struct Undo {
    captured: Option<PieceType>,
    castling: CastlingRights,
    en_passant: Option<Square>,
    halfmove_clock: u16,
    hash: u64,
}

impl Position {
    /// An empty board with White to move. Not a legal position until filled.
    pub(crate) fn empty() -> Position {
        Position {
            by_type: [Bitboard::EMPTY; 6],
            by_color: [Bitboard::EMPTY; 2],
            board: Board([Board::NOTHING; 64]),
            side: Color::White,
            castling: CastlingRights::NONE,
            en_passant: None,
            halfmove_clock: 0,
            fullmove_number: 1,
            hash: 0,
        }
    }

    #[inline(always)]
    pub fn side_to_move(&self) -> Color {
        self.side
    }

    #[inline(always)]
    pub fn castling(&self) -> CastlingRights {
        self.castling
    }

    /// The en passant target square, if an en passant capture is legal.
    #[inline(always)]
    pub fn en_passant(&self) -> Option<Square> {
        self.en_passant
    }

    #[inline(always)]
    pub fn halfmove_clock(&self) -> u16 {
        self.halfmove_clock
    }

    #[inline(always)]
    pub fn hash(&self) -> u64 {
        self.hash
    }

    #[inline(always)]
    pub fn occupied(&self) -> Bitboard {
        self.by_color[0] | self.by_color[1]
    }

    #[inline(always)]
    pub fn color(&self, color: Color) -> Bitboard {
        self.by_color[color.index()]
    }

    #[inline(always)]
    pub fn pieces(&self, color: Color, kind: PieceType) -> Bitboard {
        self.by_type[kind.index()] & self.by_color[color.index()]
    }

    #[inline(always)]
    pub fn piece_on(&self, sq: Square) -> Option<PieceType> {
        self.board.kind(sq)
    }

    #[inline(always)]
    pub fn board(&self) -> &Board {
        &self.board
    }

    pub fn color_on(&self, sq: Square) -> Option<Color> {
        [Color::White, Color::Black]
            .into_iter()
            .find(|&c| self.color(c).contains(sq))
    }

    #[inline(always)]
    pub fn king(&self, color: Color) -> Square {
        self.pieces(color, PieceType::King).first()
    }

    /// Pieces of `color` that move along ranks and files.
    #[inline(always)]
    pub(crate) fn straight_sliders(&self, color: Color) -> Bitboard {
        (self.by_type[PieceType::Rook.index()] | self.by_type[PieceType::Queen.index()])
            & self.color(color)
    }

    /// Pieces of `color` that move along diagonals.
    #[inline(always)]
    pub(crate) fn diagonal_sliders(&self, color: Color) -> Bitboard {
        (self.by_type[PieceType::Bishop.index()] | self.by_type[PieceType::Queen.index()])
            & self.color(color)
    }

    /// Pieces of `color` attacking `sq`, with sliders blocked by `occupied`.
    #[inline(always)]
    pub fn attackers(&self, sq: Square, color: Color, occupied: Bitboard) -> Bitboard {
        attacks::pawn(color.flip(), sq) & self.pieces(color, PieceType::Pawn)
            | attacks::knight(sq) & self.pieces(color, PieceType::Knight)
            | attacks::king(sq) & self.pieces(color, PieceType::King)
            | attacks::rook(sq, occupied) & self.straight_sliders(color)
            | attacks::bishop(sq, occupied) & self.diagonal_sliders(color)
    }

    /// All squares that pieces of `color` attack.
    pub fn attacked_by(&self, color: Color) -> Bitboard {
        let occupied = self.occupied();
        let mut all = 0;
        for kind in PieceType::ALL {
            for sq in self.pieces(color, kind) {
                all |= match kind {
                    PieceType::Pawn => attacks::pawn(color, sq),
                    PieceType::Knight => attacks::knight(sq),
                    PieceType::Bishop => attacks::bishop(sq, occupied),
                    PieceType::Rook => attacks::rook(sq, occupied),
                    PieceType::Queen => attacks::queen(sq, occupied),
                    PieceType::King => attacks::king(sq),
                }
                .0;
            }
        }
        Bitboard(all)
    }

    /// Enemy pieces giving check to the side to move.
    #[inline(always)]
    pub fn checkers(&self) -> Bitboard {
        self.attackers(self.king(self.side), self.side.flip(), self.occupied())
    }

    /// Whether the side to move may capture en passant from `from` to `target`
    /// without leaving its king attacked. Two pawns leave the board's lines at
    /// once here, so this tests the resulting occupancy directly.
    pub(crate) fn en_passant_is_legal(&self, from: Square, target: Square) -> bool {
        let captured = Bitboard::from_square(target.en_passant_partner());
        let occupied = self.occupied()
            ^ Bitboard::from_square(from)
            ^ captured
            ^ Bitboard::from_square(target);
        let attackers = self.attackers(self.king(self.side), self.side.flip(), occupied);
        (attackers & !captured).is_empty()
    }

    /// `target` if the side to move has a legal en passant capture there.
    pub(crate) fn usable_en_passant(&self, target: Square) -> Option<Square> {
        let mut candidates =
            attacks::pawn(self.side.flip(), target) & self.pieces(self.side, PieceType::Pawn);
        candidates
            .any(|from| self.en_passant_is_legal(from, target))
            .then_some(target)
    }

    /// Adds or removes a piece on the bitboards.
    #[inline(always)]
    fn toggle(&mut self, color: Color, kind: PieceType, squares: Bitboard) {
        self.by_type[kind.index()] ^= squares;
        self.by_color[color.index()] ^= squares;
    }

    #[inline(always)]
    pub(crate) fn put(&mut self, color: Color, kind: PieceType, sq: Square) {
        self.toggle(color, kind, Bitboard::from_square(sq));
        self.board.0[sq.index()] = Board::code(color, kind);
    }

    #[inline(always)]
    fn remove(&mut self, color: Color, kind: PieceType, sq: Square) {
        self.toggle(color, kind, Bitboard::from_square(sq));
        self.board.0[sq.index()] = Board::NOTHING;
    }

    #[inline(always)]
    fn relocate(&mut self, color: Color, kind: PieceType, from: Square, to: Square) {
        self.toggle(
            color,
            kind,
            Bitboard::from_square(from) | Bitboard::from_square(to),
        );
        self.board.0[from.index()] = Board::NOTHING;
        self.board.0[to.index()] = Board::code(color, kind);
    }

    /// Plays `m`, which must be legal here. Pass the result to `unmake`.
    #[inline]
    pub fn make(&mut self, m: Move) -> Undo {
        let us = self.side;
        let them = us.flip();
        let (from, to) = (m.from(), m.to());
        let kind = self.piece_on(from).expect("move from an empty square");
        let mut hash = self.hash ^ zobrist::black_to_move();
        let mut undo = Undo {
            captured: None,
            castling: self.castling,
            en_passant: self.en_passant,
            halfmove_clock: self.halfmove_clock,
            hash: self.hash,
        };

        self.halfmove_clock += 1;
        if let Some(sq) = self.en_passant.take() {
            hash ^= zobrist::en_passant(sq);
        }

        if m.is_capture() {
            let sq = capture_square(m);
            let captured = self.piece_on(sq).expect("capture of an empty square");
            self.remove(them, captured, sq);
            hash ^= zobrist::piece(them, captured, sq);
            undo.captured = Some(captured);
            self.halfmove_clock = 0;
        }

        self.relocate(us, kind, from, to);
        hash ^= zobrist::piece(us, kind, from);
        if let Some(promoted) = m.promotion() {
            self.remove(us, PieceType::Pawn, to);
            self.put(us, promoted, to);
            hash ^= zobrist::piece(us, promoted, to);
        } else {
            hash ^= zobrist::piece(us, kind, to);
        }

        if let Some((rook_from, rook_to)) = castling_rook(m) {
            self.relocate(us, PieceType::Rook, rook_from, rook_to);
            hash ^= zobrist::piece(us, PieceType::Rook, rook_from)
                ^ zobrist::piece(us, PieceType::Rook, rook_to);
        }

        let castling = self.castling.after_touching(from).after_touching(to);
        if castling != self.castling {
            hash ^= zobrist::castling(self.castling) ^ zobrist::castling(castling);
            self.castling = castling;
        }

        self.side = them;
        self.fullmove_number += us.index() as u16;
        if kind == PieceType::Pawn {
            self.halfmove_clock = 0;
            if m.kind() == Move::DOUBLE_PUSH {
                self.en_passant = self.usable_en_passant(to.en_passant_partner());
                if let Some(sq) = self.en_passant {
                    hash ^= zobrist::en_passant(sq);
                }
            }
        }
        self.hash = hash;
        undo
    }

    /// Takes back `m`, the last move made, using what `make` returned.
    #[inline]
    pub fn unmake(&mut self, m: Move, undo: Undo) {
        let them = self.side;
        let us = them.flip();
        let (from, to) = (m.from(), m.to());

        if let Some((rook_from, rook_to)) = castling_rook(m) {
            self.relocate(us, PieceType::Rook, rook_to, rook_from);
        }
        if let Some(promoted) = m.promotion() {
            self.remove(us, promoted, to);
            self.put(us, PieceType::Pawn, from);
        } else {
            let kind = self.piece_on(to).expect("unmake from an empty square");
            self.relocate(us, kind, to, from);
        }
        if let Some(captured) = undo.captured {
            self.put(them, captured, capture_square(m));
        }

        self.side = us;
        self.fullmove_number -= us.index() as u16;
        self.castling = undo.castling;
        self.en_passant = undo.en_passant;
        self.halfmove_clock = undo.halfmove_clock;
        self.hash = undo.hash;
    }

    /// Passes the turn, which is not a legal move but useful in the search. The
    /// side to move must not be in check. Undo with `unmake_null`.
    pub fn make_null(&mut self) -> Undo {
        let undo = Undo {
            captured: None,
            castling: self.castling,
            en_passant: self.en_passant,
            halfmove_clock: self.halfmove_clock,
            hash: self.hash,
        };
        self.hash ^= zobrist::black_to_move();
        if let Some(sq) = self.en_passant.take() {
            self.hash ^= zobrist::en_passant(sq);
        }
        // Positions on either side of a pass are not repetitions of each other.
        self.halfmove_clock = 0;
        self.fullmove_number += self.side.index() as u16;
        self.side = self.side.flip();
        undo
    }

    pub fn unmake_null(&mut self, undo: Undo) {
        self.side = self.side.flip();
        self.fullmove_number -= self.side.index() as u16;
        self.en_passant = undo.en_passant;
        self.halfmove_clock = undo.halfmove_clock;
        self.hash = undo.hash;
    }

    /// Whether `color` has anything besides pawns and the king.
    #[inline]
    pub fn has_pieces(&self, color: Color) -> bool {
        let simple = self.pieces(color, PieceType::Pawn) | self.pieces(color, PieceType::King);
        simple != self.color(color)
    }

    /// The Zobrist hash worked out from nothing but the current state.
    pub fn compute_hash(&self) -> u64 {
        let mut hash = zobrist::castling(self.castling);
        for color in [Color::White, Color::Black] {
            for kind in PieceType::ALL {
                for sq in self.pieces(color, kind) {
                    hash ^= zobrist::piece(color, kind, sq);
                }
            }
        }
        if let Some(sq) = self.en_passant {
            hash ^= zobrist::en_passant(sq);
        }
        if self.side == Color::Black {
            hash ^= zobrist::black_to_move();
        }
        hash
    }
}

/// Where the captured piece stands.
#[inline(always)]
pub(crate) fn capture_square(m: Move) -> Square {
    if m.kind() == Move::EN_PASSANT {
        m.to().en_passant_partner()
    } else {
        m.to()
    }
}

/// The rook's (from, to) squares if `m` is castling.
#[inline(always)]
pub(crate) fn castling_rook(m: Move) -> Option<(Square, Square)> {
    match m.kind() {
        Move::CASTLE_KING => Some((m.to().offset(1), m.to().offset(-1))),
        Move::CASTLE_QUEEN => Some((m.to().offset(-2), m.to().offset(1))),
        _ => None,
    }
}
