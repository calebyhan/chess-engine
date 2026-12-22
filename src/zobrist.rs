//! Fixed pseudo-random keys for Zobrist hashing.

use crate::types::{CastlingRights, Color, PieceType, Square};

/// One step of the SplitMix64 generator: returns (new state, output).
pub(crate) const fn split_mix(state: u64) -> (u64, u64) {
    let state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    (state, z ^ (z >> 31))
}

struct Keys {
    pieces: [[[u64; 64]; 6]; 2],
    castling: [u64; 16],
    en_passant: [u64; 8],
    black_to_move: u64,
}

static KEYS: Keys = {
    let mut keys = Keys {
        pieces: [[[0; 64]; 6]; 2],
        castling: [0; 16],
        en_passant: [0; 8],
        black_to_move: 0,
    };
    let mut state = 0x5eed_c4e5_5000_0001;
    let mut i = 0;
    while i < 2 * 6 * 64 {
        (state, keys.pieces[i / 384][i / 64 % 6][i % 64]) = split_mix(state);
        i += 1;
    }
    i = 0;
    while i < 16 {
        (state, keys.castling[i]) = split_mix(state);
        i += 1;
    }
    i = 0;
    while i < 8 {
        (state, keys.en_passant[i]) = split_mix(state);
        i += 1;
    }
    (_, keys.black_to_move) = split_mix(state);
    keys
};

#[inline(always)]
pub fn piece(color: Color, kind: PieceType, sq: Square) -> u64 {
    KEYS.pieces[color.index()][kind.index()][sq.index()]
}

#[inline(always)]
pub fn castling(rights: CastlingRights) -> u64 {
    KEYS.castling[rights.index()]
}

/// Only the file matters: the rank follows from the side to move.
#[inline(always)]
pub fn en_passant(sq: Square) -> u64 {
    KEYS.en_passant[sq.file() as usize]
}

#[inline(always)]
pub fn black_to_move() -> u64 {
    KEYS.black_to_move
}
