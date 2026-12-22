use chess_engine::fen::START_FEN;
use chess_engine::position::Position;

#[test]
fn valid_fens_round_trip() {
    for fen in [
        START_FEN,
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
        "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
        "rnbqkbnr/ppp1p1pp/8/3pPp2/8/8/PPPP1PPP/RNBQKBNR w KQkq f6 0 3",
        "4k2r/8/8/8/8/8/8/4K3 b k - 37 120",
    ] {
        let pos: Position = fen.parse().unwrap();
        assert_eq!(pos.to_string(), fen);
    }
}

#[test]
fn counters_are_optional() {
    let short: Position = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq -"
        .parse()
        .unwrap();
    assert_eq!(short, Position::startpos());
}

#[test]
fn invalid_fens_are_rejected() {
    for (fen, why) in [
        ("", "empty"),
        ("8/8/8/8/8/8/8/8 w - - 0 1", "no kings"),
        ("4k3/8/8/8/8/8/4K3 w - - 0 1", "seven ranks"),
        ("4k4/8/8/8/8/8/8/4K3 w - - 0 1", "rank too long"),
        ("4k2/8/8/8/8/8/8/4K3 w - - 0 1", "rank too short"),
        ("4k3/8/8/8/8/8/8/4K2x w - - 0 1", "unknown piece"),
        ("4k3/8/8/8/8/8/8/2K1K3 w - - 0 1", "two white kings"),
        ("4k2P/8/8/8/8/8/8/4K3 w - - 0 1", "pawn on the last rank"),
        ("4k3/8/8/8/QQQQQ3/QQQQQ3/8/4K3 b - - 0 1", "ten queens"),
        ("4k3/8/8/8/8/8/8/4K3 x - - 0 1", "bad side"),
        ("4k3/8/8/8/8/8/8/4K3 w K - 0 1", "castling without a rook"),
        ("4k3/8/8/8/8/8/8/4K2R w KK - 0 1", "repeated castling right"),
        ("4k3/8/8/8/8/8/8/4K3 w - e9 0 1", "bad square"),
        (
            "4k3/8/8/8/8/8/8/4K3 w - e6 0 1",
            "en passant without a pawn",
        ),
        ("4k3/8/8/8/8/8/4R3/4K3 w - - 0 1", "king can be captured"),
        ("4k3/8/8/8/8/8/8/4K3 w - - x 1", "bad clock"),
        ("4k3/8/8/8/8/8/8/4K3 w - - 0", "five fields"),
    ] {
        assert!(fen.parse::<Position>().is_err(), "accepted: {why}");
    }
}
