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

/// Whether a pair of these kinds is an input. A bishop or rook that attacks a queen is
/// attacked by it too, and so is a pawn that attacks a bishop or queen, so these
/// pairs would only repeat others.
const USED: [[bool; KINDS]; KINDS] = [
    [true, true, false, true, false],
    [true; KINDS],
    [true, true, true, true, false],
    [true, true, true, true, false],
    [true; KINDS],
];

struct Numbers {
    /// The first pair of two kinds, by whether the attacker is an enemy, its kind,
    /// whether the victim is an enemy, and its kind.
    block: [[[[u32; KINDS]; 2]; KINDS]; 2],
    /// Where an attacker on a square starts within a block, by whether it is an enemy and
    /// its kind.
    place: [[[u16; 64]; KINDS]; 2],
    /// The same for two pieces of one kind and side, where the attacker is the lower one.
    /// Less the targets below it, which are not counted.
    half: [[i16; 64]; KINDS],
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
    let mut n = Numbers {
        block: [[[[0; KINDS]; 2]; KINDS]; 2],
        place: [[[0; 64]; KINDS]; 2],
        half: [[0; 64]; KINDS],
        count: 0,
    };
    // Targets of each kind, and those above it.
    let mut all = [0; KINDS];
    let mut above = [0; KINDS];
    let mut i = 0;
    while i < KINDS * 64 {
        let (kind, sq) = (i / 64, i % 64);
        let below = (REACH[0][kind][sq] & ((1 << sq) - 1)).count_ones();
        n.place[0][kind][sq] = all[kind] as u16;
        // As many as for the other side's pawn on the square turned around.
        n.place[1][kind][sq] = n.place[0][kind][sq];
        if kind == 0 && sq >= 8 {
            n.place[1][kind][sq] =
                n.place[1][kind][sq - 1] + REACH[1][kind][sq - 1].count_ones() as u16;
        }
        n.half[kind][sq] = above[kind] as i16 - below as i16;
        all[kind] += REACH[0][kind][sq].count_ones() as usize;
        above[kind] += (REACH[0][kind][sq].count_ones() - below) as usize;
        i += 1;
    }
    let mut i = 0;
    while i < 4 * KINDS * KINDS {
        let (enemy, kind) = (i / (2 * KINDS * KINDS), i / (2 * KINDS) % KINDS);
        let (other, victim) = (i / KINDS % 2, i % KINDS);
        n.block[enemy][kind][other][victim] = n.count as u32;
        if USED[kind][victim] {
            n.count += if kind != victim || kind == 0 && enemy == other {
                all[kind]
            } else if enemy == other {
                above[kind]
            } else if enemy == 0 {
                all[kind]
            } else {
                // The own piece is the attacker.
                0
            };
        }
        i += 1;
    }
    n
};

/// An attacker on a square: what it attacks on an empty board, and the number of
/// its first pair within a block.
#[derive(Clone, Copy)]
#[repr(align(16))]
struct Attacker {
    reach: u64,
    place: i32,
    /// For two pieces of one kind and side.
    half: i32,
}

/// The same numbers, by kind plus 8 for an enemy.
static ATTACKERS: [[Attacker; 64]; 16] = {
    let mut table = [[Attacker {
        reach: 0,
        place: 0,
        half: 0,
    }; 64]; 16];
    let mut i = 0;
    while i < 2 * KINDS * 64 {
        let (enemy, kind, sq) = (i / (KINDS * 64), i / 64 % KINDS, i % 64);
        table[8 * enemy + kind][sq] = Attacker {
            reach: REACH[enemy][kind][sq],
            place: NUMBERS.place[enemy][kind][sq] as i32,
            half: NUMBERS.half[kind][sq] as i32,
        };
        i += 1;
    }
    table
};
static BLOCKS: [[u32; 16]; 16] = {
    let mut table = [[0; 16]; 16];
    let mut i = 0;
    while i < 4 * KINDS * KINDS {
        let (enemy, kind) = (i / (2 * KINDS * KINDS), i / (2 * KINDS) % KINDS);
        let (other, victim) = (i / KINDS % 2, i % KINDS);
        table[8 * enemy + kind][8 * other + victim] = NUMBERS.block[enemy][kind][other][victim];
        i += 1;
    }
    table
};

pub const PAIRS: usize = NUMBERS.count;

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
            let code = kind.index() + 8 * (color.index() ^ side);
            (code & 15, (sq.index() ^ flips[side]) & 63)
        };
        let (mut a, mut b) = (see(attacker), see(victim));
        if mutual && b < a {
            (a, b) = (b, a);
        }
        let from = &ATTACKERS[a.0][a.1];
        let before = (from.reach & ((1 << b.1) - 1)).count_ones();
        let place = if mutual && a.0 == b.0 {
            from.half
        } else {
            from.place
        };
        BLOCKS[a.0][b.0] + place as u32 + before
    })
}

/// Whether `attacker` and `victim` are an input, and not the same one as the other
/// way around.
#[inline(always)]
fn used(attacker: Piece, victim: Piece) -> bool {
    USED[attacker.1.index()][victim.1.index()]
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
    let black = pos.color(Color::Black).0 >> sq.index() & 1;
    let color = [Color::White, Color::Black][black as usize];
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

/// Squares where the two positions differ.
#[inline]
pub fn touched(before: &Position, after: &Position) -> Bitboard {
    let mut squares = Bitboard::EMPTY;
    for color in [Color::White, Color::Black] {
        squares |= before.color(color) ^ after.color(color);
    }
    for kind in PieceType::ALL {
        squares |= before.kind(kind) ^ after.kind(kind);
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
    ///
    /// Takes the pieces off and puts them on one by one. Each time only the nearest pieces
    /// around the square matter: those it attacks, those that attack it, and those that
    /// see each other across it when it is empty. A pair can be turned on and off again on
    /// the way, which cancels out.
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
        let (old, new) = (before.occupied(), after.occupied());
        let mut board = Halfway {
            before,
            after,
            done: Bitboard::EMPTY,
        };
        for sq in touched & old & !new {
            let around = Around::new(&board, sq);
            around.own_pairs(&board, piece(before, sq), &mut self.off, flips);
            around.pairs_across(&board, &mut self.on, flips);
            board.done |= Bitboard(1 << sq.index());
        }
        for sq in touched & old & new {
            let around = Around::new(&board, sq);
            around.own_pairs(&board, piece(before, sq), &mut self.off, flips);
            around.own_pairs(&board, piece(after, sq), &mut self.on, flips);
            board.done |= Bitboard(1 << sq.index());
        }
        for sq in touched & new & !old {
            let around = Around::new(&board, sq);
            around.own_pairs(&board, piece(after, sq), &mut self.on, flips);
            around.pairs_across(&board, &mut self.off, flips);
            board.done |= Bitboard(1 << sq.index());
        }
    }
}

/// A board on the way from one position to another: `after` on the squares `done`.
struct Halfway<'a> {
    before: &'a Position,
    after: &'a Position,
    done: Bitboard,
}

impl Halfway<'_> {
    #[inline(always)]
    fn squares(&self, of: impl Fn(&Position) -> Bitboard) -> Bitboard {
        of(self.before) & !self.done | of(self.after) & self.done
    }

    #[inline(always)]
    fn piece(&self, sq: Square) -> Piece {
        let done = self.done.contains(sq);
        piece(if done { self.after } else { self.before }, sq)
    }
}

/// The nearest pieces around a square, and all others that matter for it.
struct Around {
    sq: Square,
    /// The nearest pieces along ranks and files, and along diagonals.
    straight: Bitboard,
    diagonal: Bitboard,
    /// Those of them that attack this way.
    sliders: Bitboard,
    occupied: Bitboard,
    kings: Bitboard,
}

impl Around {
    #[inline(always)]
    fn new(board: &Halfway, sq: Square) -> Around {
        let occupied = board.squares(Position::occupied);
        let of = |kind| board.squares(|pos| pos.kind(kind));
        let queens = of(PieceType::Queen);
        let straight = attacks::rook(sq, occupied) & occupied;
        let diagonal = attacks::bishop(sq, occupied) & occupied;
        Around {
            sq,
            straight,
            diagonal,
            sliders: straight & (of(PieceType::Rook) | queens)
                | diagonal & (of(PieceType::Bishop) | queens),
            occupied,
            kings: of(PieceType::King),
        }
    }

    /// The pairs that `own`, on this square, is part of.
    #[inline(always)]
    fn own_pairs(&self, board: &Halfway, own: Piece, list: &mut Vec<Pair>, flips: [usize; 2]) {
        if own.1 == PieceType::King {
            return;
        }
        let victims = match own.1 {
            PieceType::Pawn => attacks::pawn(own.0, self.sq) & self.occupied,
            PieceType::Knight => attacks::knight(self.sq) & self.occupied,
            PieceType::Bishop => self.diagonal,
            PieceType::Rook => self.straight,
            _ => self.straight | self.diagonal,
        };
        for sq in victims & !self.kings {
            let victim = board.piece(sq);
            if used(own, victim) {
                list.push(number(own, victim, flips));
            }
        }
        // A pawn attacks this square if one of the other side here would attack it.
        let pawns = |color: Color| {
            attacks::pawn(color.flip(), self.sq)
                & board.squares(|pos| pos.pieces(color, PieceType::Pawn))
        };
        let attackers = self.sliders
            | attacks::knight(self.sq) & board.squares(|pos| pos.kind(PieceType::Knight))
            | pawns(Color::White)
            | pawns(Color::Black);
        for sq in attackers {
            let attacker = board.piece(sq);
            // The other way round it is in the list already.
            if !mutual(attacker, own) && used(attacker, own) {
                list.push(number(attacker, own, flips));
            }
        }
    }

    /// The pairs that see each other across this square when it is empty.
    #[inline(always)]
    fn pairs_across(&self, board: &Halfway, list: &mut Vec<Pair>, flips: [usize; 2]) {
        let near = self.straight | self.diagonal;
        for sq in self.sliders {
            let across = near & attacks::line(sq, self.sq) & !Bitboard(1 << sq.index());
            // At most one, on the other side of the square.
            for to in across & !self.kings {
                let (attacker, victim) = (board.piece(sq), board.piece(to));
                if used(attacker, victim) && (!mutual(attacker, victim) || sq.index() < to.index())
                {
                    list.push(number(attacker, victim, flips));
                }
            }
        }
    }
}

#[inline(always)]
fn push(list: &mut Vec<Pair>, pos: &Position, attacker: Piece, to: Bitboard, flips: [usize; 2]) {
    for to in to {
        let victim = piece(pos, to);
        // The other way round it comes up too.
        if used(attacker, victim) && (!mutual(attacker, victim) || attacker.2.index() < to.index())
        {
            list.push(number(attacker, victim, flips));
        }
    }
}
