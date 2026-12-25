//! Static exchange evaluation: what a capture wins or loses once both sides
//! have recaptured on the same square for as long as it pays them.

use crate::bitboard::Bitboard;
use crate::position::Position;
use crate::types::{Move, PieceType};

/// Centipawns, in `PieceType` order. The king can never be given up.
const VALUE: [i32; 6] = [100, 320, 330, 500, 950, 20_000];

/// Whether `exchange` is below `limit`. Often clear without working it out,
/// because no exchange can lose more than the piece that moves.
#[inline]
pub fn exchange_below(pos: &Position, m: Move, limit: i32) -> bool {
    if m.promotion().is_none() {
        let value = |sq| pos.piece_on(sq).map_or(0, |k| VALUE[k.index()]);
        let gain = if m.kind() == Move::EN_PASSANT {
            VALUE[0]
        } else {
            value(m.to())
        };
        if gain - value(m.from()) >= limit {
            return false;
        }
    }
    exchange(pos, m) < limit
}

/// The material balance in centipawns for the side playing `m`. Pins are
/// ignored.
pub fn exchange(pos: &Position, m: Move) -> i32 {
    let (from, to) = (m.from(), m.to());
    let value = |kind: Option<PieceType>| kind.map_or(0, |k| VALUE[k.index()]);
    let mut occupied = pos.occupied() ^ Bitboard::from_square(from);
    // gain[n] is the balance for whoever makes the nth capture, if the exchange
    // stops there.
    let mut gain = [0; 32];
    let mut standing = value(pos.piece_on(from));
    gain[0] = value(pos.piece_on(to));
    if m.kind() == Move::EN_PASSANT {
        occupied ^= Bitboard::from_square(to.en_passant_partner());
        gain[0] = VALUE[0];
    }
    if let Some(promoted) = m.promotion() {
        standing = VALUE[promoted.index()];
        gain[0] += standing - VALUE[0];
    }

    let mut side = pos.side_to_move().flip();
    let mut last = 0;
    loop {
        let attackers = pos.attackers(to, side, occupied) & occupied;
        let cheapest = PieceType::ALL.into_iter().find_map(|kind| {
            let candidates = attackers & pos.pieces(side, kind);
            (!candidates.is_empty()).then(|| (kind, candidates.first()))
        });
        let Some((kind, square)) = cheapest else {
            break;
        };
        let remaining = occupied ^ Bitboard::from_square(square);
        // The king may not capture a defended piece.
        if kind == PieceType::King
            && !(pos.attackers(to, side.flip(), remaining) & remaining).is_empty()
        {
            break;
        }
        last += 1;
        gain[last] = standing - gain[last - 1];
        standing = VALUE[kind.index()];
        occupied = remaining;
        side = side.flip();
    }
    // Working back, each side captures only if that beats stopping.
    while last > 0 {
        gain[last - 1] = (-gain[last]).min(gain[last - 1]);
        last -= 1;
    }
    gain[0]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Game;

    #[test]
    fn the_shortcut_agrees() {
        for fen in [
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "n1n5/PPPk4/8/8/8/8/4Kppp/5N1N b - - 0 1",
            "rnbqkbnr/ppp1p1pp/8/3pPp2/8/8/PPPP1PPP/RNBQKBNR w KQkq f6 0 3",
        ] {
            let pos: Position = fen.parse().unwrap();
            for &m in pos.legal_moves().iter() {
                for limit in (-1_000..=1_000).step_by(50) {
                    assert_eq!(
                        exchange_below(&pos, m, limit),
                        exchange(&pos, m) < limit,
                        "{fen} {m}"
                    );
                }
            }
        }
    }

    #[test]
    fn exchanges() {
        for (fen, uci, expected) in [
            // Free pawn.
            ("4k3/8/8/4p3/8/8/8/4RK2 w - - 0 1", "e1e5", 100),
            // Pawn defended by a pawn.
            ("4k3/8/3p4/4p3/8/8/8/4RK2 w - - 0 1", "e1e5", -400),
            // Rooks doubled behind each other, one defender.
            ("4k3/4r3/8/4p3/8/8/4R3/4RK2 w - - 0 1", "e2e5", 100),
            // Knight takes a pawn defended by a knight and a bishop.
            ("4k3/6b1/2n5/4p3/8/5N2/8/4RK2 w - - 0 1", "f3e5", 100 - 320),
            // The king may recapture only if nothing else attacks.
            ("8/8/4k3/4p3/8/8/8/4RK2 w - - 0 1", "e1e5", 100 - 500),
            ("8/8/4k3/4p3/8/8/4R3/4RK2 w - - 0 1", "e2e5", 100),
            // En passant and promotion.
            ("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1", "e5d6", 100),
            ("3rk3/2P5/8/8/8/8/8/4K3 w - - 0 1", "c7d8q", 500 - 100),
            // Quiet move onto an attacked square.
            ("6k1/8/3p4/8/8/8/8/4RK2 w - - 0 1", "e1e5", -500),
        ] {
            let game = Game::new(fen.parse().unwrap());
            let m = game.parse_move(uci).unwrap();
            assert_eq!(exchange(game.position(), m), expected, "{uci} in {fen}");
        }
    }
}
