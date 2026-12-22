//! Hand-written evaluation: material and piece-square tables, blended between
//! middlegame and endgame values by how much material is left.

use crate::position::Position;
use crate::types::{Color, PieceType};

type Table = [i32; 64];

/// Centipawns, in `PieceType` order.
const MATERIAL: [i32; 6] = [100, 320, 330, 500, 950, 0];

/// How much each piece type counts towards the middlegame.
const PHASE: [i32; 6] = [0, 1, 1, 2, 4, 0];
const FULL_PHASE: i32 = 24;

// The tables are laid out as White sees the board, with a8 at the top left.

#[rustfmt::skip]
const PAWN_MIDDLE: Table = [
      0,   0,   0,   0,   0,   0,   0,   0,
     60,  65,  65,  70,  70,  65,  65,  60,
     15,  20,  28,  35,  35,  28,  20,  15,
      4,   6,  12,  24,  24,  12,   6,   4,
      0,   0,   8,  22,  22,   4,   0,   0,
      2,   0,   2,   6,   6,  -4,   0,   2,
      2,   6,   4, -18, -18,   8,   8,   2,
      0,   0,   0,   0,   0,   0,   0,   0,
];

#[rustfmt::skip]
const PAWN_END: Table = [
      0,   0,   0,   0,   0,   0,   0,   0,
     95,  95,  90,  85,  85,  90,  95,  95,
     55,  55,  50,  45,  45,  50,  55,  55,
     28,  26,  22,  20,  20,  22,  26,  28,
     12,  12,   8,   6,   6,   8,  12,  12,
      3,   3,   0,   0,   0,   0,   3,   3,
      0,   0,   0,   0,   0,   0,   0,   0,
      0,   0,   0,   0,   0,   0,   0,   0,
];

#[rustfmt::skip]
const KNIGHT: Table = [
    -55, -35, -25, -22, -22, -25, -35, -55,
    -35, -15,   2,   4,   4,   2, -15, -35,
    -22,   4,  16,  20,  20,  16,   4, -22,
    -20,   6,  20,  26,  26,  20,   6, -20,
    -20,   4,  18,  24,  24,  18,   4, -20,
    -24,   2,  14,  16,  16,  14,   2, -24,
    -36, -18,   0,   4,   4,   0, -18, -36,
    -55, -30, -26, -22, -22, -26, -30, -55,
];

#[rustfmt::skip]
const BISHOP: Table = [
    -18, -10, -10,  -8,  -8, -10, -10, -18,
    -10,   2,   2,   2,   2,   2,   2, -10,
     -8,   4,   8,  10,  10,   8,   4,  -8,
     -6,   8,  10,  16,  16,  10,   8,  -6,
     -6,   6,  14,  16,  16,  14,   6,  -6,
     -6,  10,  10,  10,  10,  10,  10,  -6,
     -8,  12,   4,   6,   6,   4,  12,  -8,
    -18,  -8, -14,  -8,  -8, -14,  -8, -18,
];

#[rustfmt::skip]
const ROOK: Table = [
      6,   6,   8,  10,  10,   8,   6,   6,
     14,  18,  18,  18,  18,  18,  18,  14,
     -2,   2,   4,   4,   4,   4,   2,  -2,
     -4,   0,   2,   2,   2,   2,   0,  -4,
     -6,   0,   0,   2,   2,   0,   0,  -6,
     -6,   0,   0,   2,   2,   0,   0,  -6,
     -8,  -2,   0,   4,   4,   0,  -2,  -8,
     -4,  -2,   4,  10,  10,   6,  -2,  -4,
];

#[rustfmt::skip]
const QUEEN: Table = [
    -16,  -8,  -6,  -2,  -2,  -6,  -8, -16,
     -8,  -4,   2,   2,   2,   2,  -4,  -8,
     -4,   2,   6,   8,   8,   6,   2,  -4,
     -2,   2,   8,  10,  10,   8,   2,  -2,
     -2,   2,   8,  10,  10,   8,   2,  -2,
     -6,   4,   6,   6,   6,   6,   2,  -6,
    -10,  -2,   4,   4,   4,   2,  -2, -10,
    -18, -12,  -8,   0,  -4, -10, -12, -18,
];

#[rustfmt::skip]
const KING_MIDDLE: Table = [
    -60, -65, -70, -75, -75, -70, -65, -60,
    -55, -60, -65, -70, -70, -65, -60, -55,
    -45, -50, -60, -65, -65, -60, -50, -45,
    -35, -45, -50, -60, -60, -50, -45, -35,
    -25, -32, -40, -50, -50, -40, -32, -25,
    -12, -18, -26, -32, -32, -26, -18, -12,
     12,  10,  -8, -18, -18,  -8,  10,  12,
     18,  32,  16, -10,  -2, -10,  34,  20,
];

#[rustfmt::skip]
const KING_END: Table = [
    -50, -32, -22, -16, -16, -22, -32, -50,
    -28, -10,   2,   8,   8,   2, -10, -28,
    -18,   4,  20,  26,  26,  20,   4, -18,
    -16,   6,  26,  36,  36,  26,   6, -16,
    -18,   2,  24,  34,  34,  24,   2, -18,
    -22,  -4,  14,  20,  20,  14,  -4, -22,
    -32, -14,   0,   4,   4,   0, -14, -32,
    -55, -36, -24, -20, -20, -24, -36, -55,
];

/// Material plus table value, indexed by [white, black][piece][square].
const fn build(tables: [Table; 6]) -> [[Table; 6]; 2] {
    let mut out = [[[0; 64]; 6]; 2];
    let mut piece = 0;
    while piece < 6 {
        let mut sq = 0;
        while sq < 64 {
            // Square 0 is a1 but the tables start at a8, so White's are flipped.
            out[0][piece][sq] = MATERIAL[piece] + tables[piece][sq ^ 56];
            out[1][piece][sq] = MATERIAL[piece] + tables[piece][sq];
            sq += 1;
        }
        piece += 1;
    }
    out
}

static MIDDLE: [[Table; 6]; 2] = build([PAWN_MIDDLE, KNIGHT, BISHOP, ROOK, QUEEN, KING_MIDDLE]);
static END: [[Table; 6]; 2] = build([PAWN_END, KNIGHT, BISHOP, ROOK, QUEEN, KING_END]);

/// Centipawns from the point of view of the side to move.
pub fn evaluate(pos: &Position) -> i32 {
    let mut middle = [0; 2];
    let mut end = [0; 2];
    let mut phase = 0;
    for color in [Color::White, Color::Black] {
        let c = color.index();
        for kind in PieceType::ALL {
            let k = kind.index();
            for sq in pos.pieces(color, kind) {
                middle[c] += MIDDLE[c][k][sq.index()];
                end[c] += END[c][k][sq.index()];
                phase += PHASE[k];
            }
        }
    }
    let us = pos.side_to_move().index();
    let phase = phase.min(FULL_PHASE); // promotions can exceed the start
    let middle = middle[us] - middle[us ^ 1];
    let end = end[us] - end[us ^ 1];
    (middle * phase + end * (FULL_PHASE - phase)) / FULL_PHASE
}
