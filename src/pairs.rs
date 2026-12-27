//! Pairs of pieces where one attacks or defends the other, as inputs for the
//! network. Kings are left out on both sides of a pair.
//!
//! Each side numbers the pairs as it sees the board, its own pieces first and mirrored
//! when its king is on files e to h. The trainer in `trainer/src/inputs.rs` must number
//! them the same way.

use crate::attacks;
use crate::bitboard::Bitboard;
use crate::position::Position;
use crate::types::{Color, PieceType, Square};

const KINDS: usize = 5;

struct Numbers {
    /// The first pair of an attacker, by whether it is an enemy, kind and square.
    first: [[[u16; 64]; KINDS]; 2],
    /// Attacker and target square pairs on an empty board.
    count: usize,
}

/// Squares that a piece attacks on an empty board. No pawn stands on the first or
/// last rank, so it attacks nothing from there.
const REACH: [[[u64; 64]; KINDS]; 2] = {
    let mut reach = [[[0; 64]; KINDS]; 2];
    let mut sq = 0usize;
    while sq < 64 {
        let mut to = 0usize;
        while to < 64 {
            let df = (to % 8) as i32 - (sq % 8) as i32;
            let dr = (to / 8) as i32 - (sq / 8) as i32;
            let (af, ar) = (df.abs(), dr.abs());
            let straight = (af == 0) != (ar == 0);
            let diagonal = af == ar && af != 0;
            let pawn = af == 1 && sq >= 8 && sq < 56;
            let hits = [
                [pawn && dr == 1, pawn && dr == -1],
                [af * ar == 2; 2],
                [diagonal; 2],
                [straight; 2],
                [straight || diagonal; 2],
            ];
            let mut kind = 0;
            while kind < KINDS {
                reach[0][kind][sq] |= (hits[kind][0] as u64) << to;
                reach[1][kind][sq] |= (hits[kind][1] as u64) << to;
                kind += 1;
            }
            to += 1;
        }
        sq += 1;
    }
    reach
};

const NUMBERS: Numbers = {
    let mut numbers = Numbers {
        first: [[[0; 64]; KINDS]; 2],
        count: 0,
    };
    let mut i = 0;
    while i < 2 * KINDS * 64 {
        let (enemy, kind, sq) = (i / (KINDS * 64), i / 64 % KINDS, i % 64);
        numbers.first[enemy][kind][sq] = numbers.count as u16;
        numbers.count += REACH[enemy][kind][sq].count_ones() as usize;
        i += 1;
    }
    numbers
};

static REACH_TABLE: [[[u64; 64]; KINDS]; 2] = REACH;
static FIRST: [[[u16; 64]; KINDS]; 2] = NUMBERS.first;

pub const PAIRS: usize = 2 * KINDS * NUMBERS.count;

/// One pair, numbered for White and for Black.
pub type Pair = [u32; 2];

type Piece = (Color, PieceType, Square);

/// Two pieces of one kind attack each other or neither does, except for pawns of one
/// side. They count once, with the own or the lower one as the attacker.
#[inline(always)]
fn mutual(a: Piece, b: Piece) -> bool {
    a.1 == b.1 && (a.1 != PieceType::Pawn || a.0 != b.0)
}

/// The pair of `attacker` and `victim`. `flips` is what White and Black each change in
/// a square's number to see the board their way.
#[inline(always)]
fn number(attacker: Piece, victim: Piece, flips: [usize; 2]) -> Pair {
    let mutual = mutual(attacker, victim);
    [0, 1].map(|side| {
        let see = |(color, kind, sq): Piece| {
            (color.index() ^ side, kind.index(), sq.index() ^ flips[side])
        };
        let (mut a, mut b) = (see(attacker), see(victim));
        if mutual && (b.0, b.2) < (a.0, a.2) {
            (a, b) = (b, a);
        }
        let before = REACH_TABLE[a.0][a.1][a.2] & ((1 << b.2) - 1);
        ((b.0 * KINDS + b.1) * NUMBERS.count) as u32
            + u32::from(FIRST[a.0][a.1][a.2])
            + before.count_ones()
    })
}

#[inline(always)]
fn attacks_of(color: Color, kind: PieceType, sq: Square, occupied: Bitboard) -> Bitboard {
    match kind {
        PieceType::Pawn => attacks::pawn(color, sq),
        PieceType::Knight => attacks::knight(sq),
        PieceType::Bishop => attacks::bishop(sq, occupied),
        PieceType::Rook => attacks::rook(sq, occupied),
        PieceType::Queen => attacks::queen(sq, occupied),
        PieceType::King => Bitboard::EMPTY,
    }
}

/// The kind and owner of the piece on `sq`, which must not be empty.
#[inline(always)]
pub fn piece(pos: &Position, sq: Square) -> Piece {
    let color = if pos.color(Color::White).contains(sq) {
        Color::White
    } else {
        Color::Black
    };
    let kind = pos.piece_on(sq).expect("a piece on an occupied square");
    (color, kind, sq)
}

/// Pieces other than kings that the piece attacks or defends.
#[inline(always)]
fn victims(pos: &Position, (color, kind, sq): Piece) -> Bitboard {
    let occupied = pos.occupied();
    let kings =
        pos.pieces(Color::White, PieceType::King) | pos.pieces(Color::Black, PieceType::King);
    attacks_of(color, kind, sq, occupied) & occupied & !kings
}

/// Pieces other than kings, of both sides, that attack `sq`.
#[inline(always)]
fn attackers(pos: &Position, sq: Square) -> Bitboard {
    let occupied = pos.occupied();
    let of = |kind| pos.pieces(Color::White, kind) | pos.pieces(Color::Black, kind);
    let queens = of(PieceType::Queen);
    // A pawn attacks `sq` if one of the other side there would attack it.
    attacks::pawn(Color::Black, sq) & pos.pieces(Color::White, PieceType::Pawn)
        | attacks::pawn(Color::White, sq) & pos.pieces(Color::Black, PieceType::Pawn)
        | attacks::knight(sq) & of(PieceType::Knight)
        | attacks::rook(sq, occupied) & (of(PieceType::Rook) | queens)
        | attacks::bishop(sq, occupied) & (of(PieceType::Bishop) | queens)
}

/// Squares where the two positions differ.
#[inline]
pub fn touched(before: &Position, after: &Position) -> Bitboard {
    let mut squares = Bitboard::EMPTY;
    for color in [Color::White, Color::Black] {
        for kind in PieceType::ALL {
            squares |= before.pieces(color, kind) ^ after.pieces(color, kind);
        }
    }
    squares
}

/// Pairs to turn on and off to get from one position to another.
#[derive(Clone, Default)]
pub struct Changes {
    pub on: Vec<Pair>,
    pub off: Vec<Pair>,
}

impl Changes {
    /// Sets this to every pair in `pos`, and nothing to turn off.
    pub fn all(&mut self, pos: &Position, flips: [usize; 2]) {
        self.on.clear();
        self.off.clear();
        for sq in pos.occupied() {
            let attacker = piece(pos, sq);
            push(&mut self.on, pos, attacker, victims(pos, attacker), flips);
        }
    }

    /// Sets this to the pairs that differ, given the squares that do.
    #[inline]
    pub fn find(
        &mut self,
        before: &Position,
        after: &Position,
        touched: Bitboard,
        flips: [usize; 2],
    ) {
        self.on.clear();
        self.off.clear();
        // Only pieces that attack a changed square, before or after, can have
        // other pairs than they had.
        let mut nearby = Bitboard::EMPTY;
        for sq in touched {
            nearby |= attackers(before, sq) | attackers(after, sq);
        }
        for sq in nearby & !touched {
            let attacker = piece(before, sq);
            let (old, new) = (victims(before, attacker), victims(after, attacker));
            let same = old & new & !touched;
            push(&mut self.off, before, attacker, old & !same, flips);
            push(&mut self.on, after, attacker, new & !same, flips);
        }
        for (pos, list) in [(before, &mut self.off), (after, &mut self.on)] {
            for sq in touched & pos.occupied() {
                let attacker = piece(pos, sq);
                push(list, pos, attacker, victims(pos, attacker), flips);
            }
        }
    }
}

#[inline(always)]
fn push(list: &mut Vec<Pair>, pos: &Position, attacker: Piece, to: Bitboard, flips: [usize; 2]) {
    for to in to {
        let victim = piece(pos, to);
        // The other way round it comes up too.
        if !mutual(attacker, victim) || attacker.2.index() < to.index() {
            list.push(number(attacker, victim, flips));
        }
    }
}
