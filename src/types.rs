//! Basic value types: colours, pieces, squares, castling rights and moves.

use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Color {
    White,
    Black,
}

impl Color {
    #[inline(always)]
    pub const fn index(self) -> usize {
        self as usize
    }

    #[inline(always)]
    pub const fn flip(self) -> Color {
        match self {
            Color::White => Color::Black,
            Color::Black => Color::White,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum PieceType {
    Pawn,
    Knight,
    Bishop,
    Rook,
    Queen,
    King,
}

impl PieceType {
    pub const ALL: [PieceType; 6] = [
        PieceType::Pawn,
        PieceType::Knight,
        PieceType::Bishop,
        PieceType::Rook,
        PieceType::Queen,
        PieceType::King,
    ];

    #[inline(always)]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Lower-case FEN letter.
    pub const fn letter(self) -> char {
        match self {
            PieceType::Pawn => 'p',
            PieceType::Knight => 'n',
            PieceType::Bishop => 'b',
            PieceType::Rook => 'r',
            PieceType::Queen => 'q',
            PieceType::King => 'k',
        }
    }

    pub fn from_letter(c: char) -> Option<PieceType> {
        let c = c.to_ascii_lowercase();
        PieceType::ALL.into_iter().find(|p| p.letter() == c)
    }
}

/// A board square. a1 = 0, b1 = 1, ..., h8 = 63.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Square(u8);

impl Square {
    pub const A1: Square = Square(0);
    pub const C1: Square = Square(2);
    pub const D1: Square = Square(3);
    pub const E1: Square = Square(4);
    pub const F1: Square = Square(5);
    pub const G1: Square = Square(6);
    pub const H1: Square = Square(7);
    pub const A8: Square = Square(56);
    pub const C8: Square = Square(58);
    pub const D8: Square = Square(59);
    pub const E8: Square = Square(60);
    pub const F8: Square = Square(61);
    pub const G8: Square = Square(62);
    pub const H8: Square = Square(63);

    /// `index` must be below 64.
    #[inline(always)]
    pub const fn new(index: u8) -> Square {
        debug_assert!(index < 64);
        Square(index)
    }

    #[inline(always)]
    pub const fn from_coords(file: u8, rank: u8) -> Square {
        Square::new(rank * 8 + file)
    }

    /// Masked so the compiler can drop bounds checks on 64-entry tables.
    #[inline(always)]
    pub const fn index(self) -> usize {
        (self.0 & 63) as usize
    }

    #[inline(always)]
    pub const fn file(self) -> u8 {
        self.0 & 7
    }

    #[inline(always)]
    pub const fn rank(self) -> u8 {
        self.0 >> 3
    }

    /// The square `delta` steps away. The caller guarantees it is on the board.
    #[inline(always)]
    pub const fn offset(self, delta: i8) -> Square {
        Square::new((self.0 as i8 + delta) as u8)
    }

    /// Swaps rank 3 with 4 and rank 5 with 6. Maps an en passant target square
    /// to the square of the pawn being captured, and back.
    #[inline(always)]
    pub const fn en_passant_partner(self) -> Square {
        Square(self.0 ^ 8)
    }

    pub fn parse(s: &str) -> Option<Square> {
        match s.as_bytes() {
            [f @ b'a'..=b'h', r @ b'1'..=b'8'] => Some(Square::from_coords(f - b'a', r - b'1')),
            _ => None,
        }
    }
}

impl fmt::Display for Square {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}{}",
            (b'a' + self.file()) as char,
            (b'1' + self.rank()) as char
        )
    }
}

/// The four castling rights as bits.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CastlingRights(u8);

impl CastlingRights {
    pub const NONE: CastlingRights = CastlingRights(0);
    pub const WHITE_KING: CastlingRights = CastlingRights(1);
    pub const WHITE_QUEEN: CastlingRights = CastlingRights(2);
    pub const BLACK_KING: CastlingRights = CastlingRights(4);
    pub const BLACK_QUEEN: CastlingRights = CastlingRights(8);

    #[inline(always)]
    pub const fn index(self) -> usize {
        (self.0 & 15) as usize
    }

    #[inline(always)]
    pub const fn has(self, right: CastlingRights) -> bool {
        self.0 & right.0 != 0
    }

    #[inline(always)]
    pub const fn with(self, right: CastlingRights) -> CastlingRights {
        CastlingRights(self.0 | right.0)
    }

    /// Rights left after a move from or to `sq`.
    #[inline(always)]
    pub const fn after_touching(self, sq: Square) -> CastlingRights {
        CastlingRights(self.0 & RIGHTS_KEPT[sq.index()])
    }
}

const RIGHTS_KEPT: [u8; 64] = {
    let mut t = [15u8; 64];
    t[Square::A1.index()] = 15 & !2;
    t[Square::E1.index()] = 15 & !3;
    t[Square::H1.index()] = 15 & !1;
    t[Square::A8.index()] = 15 & !8;
    t[Square::E8.index()] = 15 & !12;
    t[Square::H8.index()] = 15 & !4;
    t
};

/// A move in 16 bits: from (0-5), to (6-11), kind (12-15).
///
/// In the kind, bit 2 marks a capture and bit 3 marks a promotion. For
/// promotions, the low two bits select knight, bishop, rook or queen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Move(u16);

impl Move {
    pub const QUIET: u16 = 0;
    pub const DOUBLE_PUSH: u16 = 1;
    pub const CASTLE_KING: u16 = 2;
    pub const CASTLE_QUEEN: u16 = 3;
    pub const CAPTURE: u16 = 4;
    pub const EN_PASSANT: u16 = 5;
    pub const PROMOTION: u16 = 8;

    /// Placeholder (a1a1), never a legal move.
    pub const NULL: Move = Move(0);

    #[inline(always)]
    pub const fn new(from: Square, to: Square, kind: u16) -> Move {
        Move(from.index() as u16 | (to.index() as u16) << 6 | kind << 12)
    }

    /// The move as a number, never zero for a real move.
    #[inline(always)]
    pub const fn to_bits(self) -> u16 {
        self.0
    }

    /// The reverse of `to_bits`, with zero meaning no move.
    #[inline(always)]
    pub const fn from_bits(bits: u16) -> Option<Move> {
        if bits == 0 { None } else { Some(Move(bits)) }
    }

    #[inline(always)]
    pub const fn from(self) -> Square {
        Square((self.0 & 63) as u8)
    }

    #[inline(always)]
    pub const fn to(self) -> Square {
        Square((self.0 >> 6 & 63) as u8)
    }

    #[inline(always)]
    pub const fn kind(self) -> u16 {
        self.0 >> 12
    }

    #[inline(always)]
    pub const fn is_capture(self) -> bool {
        self.kind() & Self::CAPTURE != 0
    }

    #[inline(always)]
    pub const fn promotion(self) -> Option<PieceType> {
        if self.kind() & Self::PROMOTION == 0 {
            return None;
        }
        Some(match self.kind() & 3 {
            0 => PieceType::Knight,
            1 => PieceType::Bishop,
            2 => PieceType::Rook,
            _ => PieceType::Queen,
        })
    }
}

/// UCI long algebraic notation, such as `e2e4` or `a7a8q`.
impl fmt::Display for Move {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.from(), self.to())?;
        match self.promotion() {
            Some(p) => write!(f, "{}", p.letter()),
            None => Ok(()),
        }
    }
}
