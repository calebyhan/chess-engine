//! Make and unmake, and the incremental Zobrist hash, checked at every node.

use chess_engine::position::Position;
use chess_engine::types::{Color, Move, PieceType, Square};

/// Chosen to cover castling, promotion, en passant, pins and checks.
const POSITIONS: [&str; 6] = [
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
    "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
    "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
    "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
    "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
    "rnbqkbnr/ppp1p1pp/8/3pPp2/8/8/PPPP1PPP/RNBQKBNR w KQkq f6 0 3",
];

fn pos(fen: &str) -> Position {
    fen.parse().unwrap()
}

fn find(p: &Position, uci: &str) -> Move {
    *p.legal_moves()
        .iter()
        .find(|m| m.to_string() == uci)
        .unwrap_or_else(|| panic!("{uci} is not legal in {p}"))
}

fn play(p: &mut Position, moves: &str) {
    for uci in moves.split_whitespace() {
        let _ = p.make(find(p, uci));
    }
}

/// The bitboards and the square-by-square board must describe the same pieces.
fn assert_consistent(p: &Position) {
    for i in 0..64 {
        let sq = Square::new(i);
        let mut found = Vec::new();
        for color in [Color::White, Color::Black] {
            for kind in PieceType::ALL {
                if p.pieces(color, kind).contains(sq) {
                    found.push((color, kind));
                }
            }
        }
        let expected: Vec<_> = p.color_on(sq).zip(p.piece_on(sq)).into_iter().collect();
        assert_eq!(found, expected, "{sq} in {p}");
    }
}

/// The captures and promotions alone must match those among all legal moves.
fn assert_forcing_moves(p: &Position) {
    let is_forcing = |m: &Move| m.is_capture() || m.promotion().is_some();
    let sorted = |moves: Vec<Move>| {
        let mut names: Vec<_> = moves.iter().map(|m| m.to_string()).collect();
        names.sort();
        names
    };
    let expected = p.legal_moves().iter().copied().filter(is_forcing).collect();
    let found = p.forcing_moves().to_vec();
    assert_eq!(sorted(found), sorted(expected), "forcing moves in {p}");
}

/// Which kinds of move the walk has played, indexed by `Move::kind`.
type Seen = [u64; 16];

fn walk(p: &mut Position, depth: u32, seen: &mut Seen) {
    assert_eq!(p.hash(), p.compute_hash(), "incremental hash in {p}");
    assert_consistent(p);
    assert_forcing_moves(p);
    if depth == 0 {
        return;
    }
    let before = p.clone();
    for &m in p.legal_moves().iter() {
        seen[m.kind() as usize] += 1;
        let undo = p.make(m);
        walk(p, depth - 1, seen);
        p.unmake(m, undo);
        // Compares every field, including the hash and move counters.
        assert_eq!(*p, before, "unmake of {m}");
    }
}

#[test]
fn unmake_restores_and_hash_matches_at_every_node() {
    let mut seen = Seen::default();
    for fen in POSITIONS {
        walk(&mut pos(fen), 3, &mut seen);
    }
    // Kinds 6 and 7 do not exist. Every other kind must have been exercised.
    for (kind, &count) in seen.iter().enumerate() {
        assert_eq!(count == 0, kind == 6 || kind == 7, "kind {kind}: {count}");
    }
}

/// Long pseudo-random games reach positions a shallow walk does not.
#[test]
fn random_games_unmake_back_to_the_start() {
    let mut rng = 0x1234_5678_9abc_def1u64;
    for game in 0..200 {
        let mut p = pos(POSITIONS[game % POSITIONS.len()]);
        let mut history = Vec::new();
        for _ in 0..200 {
            let moves = p.legal_moves();
            if moves.is_empty() {
                break;
            }
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            let m = moves[(rng % moves.len() as u64) as usize];
            let before = p.clone();
            history.push((m, p.make(m), before));
            assert_eq!(p.hash(), p.compute_hash(), "incremental hash in {p}");
            assert_consistent(&p);
            // A position read back from its own FEN is the same position.
            assert_eq!(pos(&p.to_string()), p);
        }
        while let Some((m, undo, before)) = history.pop() {
            p.unmake(m, undo);
            assert_eq!(p, before, "unmake of {m}");
        }
    }
}

#[test]
fn transpositions_share_a_hash() {
    let mut a = Position::startpos();
    let mut b = Position::startpos();
    play(&mut a, "g1f3 g8f6 b1c3");
    play(&mut b, "b1c3 g8f6 g1f3");
    assert_eq!(a.hash(), b.hash());
}

#[test]
fn hash_covers_side_castling_and_en_passant() {
    let base = pos("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1").hash();
    assert_ne!(base, pos("r3k2r/8/8/8/8/8/8/R3K2R b KQkq - 0 1").hash());
    for rights in ["-", "K", "Q", "k", "q", "KQk"] {
        let other = pos(&format!("r3k2r/8/8/8/8/8/8/R3K2R w {rights} - 0 1"));
        assert_ne!(base, other.hash(), "{rights}");
    }
    let with = pos("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1");
    let without = pos("4k3/8/8/3pP3/8/8/8/4K3 w - - 0 1");
    assert_ne!(with.hash(), without.hash());
}

/// An en passant square nobody can use must not change the hash, or repeated
/// positions would be missed.
#[test]
fn unusable_en_passant_is_dropped() {
    let mut p = Position::startpos();
    play(&mut p, "e2e4");
    assert_eq!(p.en_passant(), None);
    // The capturing pawn is pinned to its king along the file.
    let mut p = pos("4r1k1/3p4/8/4P3/8/8/8/4K3 b - - 0 1");
    play(&mut p, "d7d5");
    assert_eq!(p.en_passant(), None);
    // Both pawns leave the rank and expose the king to the rook.
    let mut p = pos("6k1/3p4/8/K3P2r/8/8/8/8 b - - 0 1");
    play(&mut p, "d7d5");
    assert_eq!(p.en_passant(), None);
    // With nothing in the way, it is kept.
    let mut p = pos("6k1/3p4/8/4P3/8/8/8/4K3 b - - 0 1");
    play(&mut p, "d7d5");
    assert_eq!(p.en_passant(), Square::parse("d6"));
}

#[test]
fn passing_the_turn_is_undone_and_keeps_the_hash_right() {
    for fen in POSITIONS {
        let mut p = pos(fen);
        let before = p.clone();
        let undo = p.make_null();
        assert_ne!(p.side_to_move(), before.side_to_move());
        assert_eq!(p.en_passant(), None);
        assert_eq!(p.hash(), p.compute_hash());
        p.unmake_null(undo);
        assert_eq!(p, before);
    }
}
