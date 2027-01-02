//! Inputs that tell which pieces attack which, and which pawns are near each other.
//! The numbering must match the engine's.
//!
//! A side sees its own pawns go up the board, and the files mirrored when its own
//! king is on files e to h.

use bullet_lib::game::{formats::bulletformat::ChessBoard, inputs::SparseInputType};

use std::sync::LazyLock;

/// Inputs for one piece on one square.
pub const PIECES: usize = 768;
/// Which set of piece inputs to use for a king on files a to d, rank by rank.
const KING_AREA: [usize; 32] = {
    let mut areas = [3; 32];
    (areas[0], areas[1], areas[2], areas[3]) = (0, 0, 1, 1);
    (areas[4], areas[5], areas[6], areas[7]) = (2, 2, 2, 2);
    areas
};
pub const KING_AREAS: usize = 4;
/// The pieces come first, once for each king area.
const PAIRS_FROM: usize = PIECES * KING_AREAS;
const KING: usize = 5;
/// Most pairs used of one position. Far more than normal games reach.
const MOST_PAIRS: usize = 128;
/// The same for two pawns of which neither attacks the other.
const MOST_PAWN_PAIRS: usize = 64;

const ROOK: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];
const BISHOP: [(i32, i32); 4] = [(1, 1), (-1, 1), (-1, -1), (1, -1)];
const KNIGHT: [(i32, i32); 8] = [
    (1, 2),
    (2, 1),
    (2, -1),
    (1, -2),
    (-1, -2),
    (-2, -1),
    (-2, 1),
    (-1, 2),
];

/// Which kinds a piece counts as attacking, by attacker and victim. The pairs left
/// out would only repeat others: a bishop or rook that attacks a queen is attacked by
/// it too, and so is a pawn that attacks a bishop or queen.
const USED: [[bool; KING]; KING] = [
    [true, true, false, true, false],
    [true; KING],
    [true, true, true, true, false],
    [true, true, true, true, false],
    [true; KING],
];

struct Tables {
    /// By direction: the four of a rook, then the four of a bishop. The first two
    /// of each go to higher squares.
    rays: [[u64; 64]; 8],
    /// Squares attacked on an empty board, by owner, kind and square.
    reach: [[[u64; 64]; 6]; 2],
    /// Number of the first pair, by owner, kind, owner and kind of the two pieces.
    blocks: [[[[usize; KING]; 2]; KING]; 2],
    /// Pairs of a block before those of an attacker's square, for all targets and for those above it.
    before: [[[[usize; 64]; 2]; KING]; 2],
    pairs: usize,
}

static TABLES: LazyLock<Tables> = LazyLock::new(|| {
    let walk = |sq: usize, (df, dr): (i32, i32), most: usize| {
        let (mut f, mut r, mut set) = (sq as i32 % 8, sq as i32 / 8, 0u64);
        for _ in 0..most {
            (f, r) = (f + df, r + dr);
            if !(0..8).contains(&f) || !(0..8).contains(&r) {
                break;
            }
            set |= 1 << (8 * r + f);
        }
        set
    };
    let mut t = Tables {
        rays: [[0; 64]; 8],
        reach: [[[0; 64]; 6]; 2],
        blocks: [[[[0; KING]; 2]; KING]; 2],
        before: [[[[0; 64]; 2]; KING]; 2],
        pairs: 0,
    };
    for sq in 0..64 {
        for d in 0..4 {
            t.rays[d][sq] = walk(sq, ROOK[d], 7);
            t.rays[d + 4][sq] = walk(sq, BISHOP[d], 7);
        }
        let join =
            |steps: &[(i32, i32)], most| steps.iter().fold(0, |set, &s| set | walk(sq, s, most));
        for owner in 0..2 {
            let up = 1 - 2 * owner as i32;
            // No pawn stands on the first or last rank.
            let pawn = if (8..56).contains(&sq) {
                join(&[(-1, up), (1, up)], 1)
            } else {
                0
            };
            let (rook, bishop) = (join(&ROOK, 7), join(&BISHOP, 7));
            let king = join(&ROOK, 1) | join(&BISHOP, 1);
            for (kind, set) in [pawn, join(&KNIGHT, 1), bishop, rook, rook | bishop, king]
                .into_iter()
                .enumerate()
            {
                t.reach[owner][kind][sq] = set;
            }
        }
    }
    for owner in 0..2 {
        for kind in 0..KING {
            let (mut all, mut above) = (0, 0);
            for sq in 0..64 {
                t.before[owner][kind][0][sq] = all;
                t.before[owner][kind][1][sq] = above;
                let reach = t.reach[owner][kind][sq];
                all += reach.count_ones() as usize;
                above += (reach & !((1 << sq) - 1)).count_ones() as usize;
            }
            for victim_owner in 0..2 {
                for victim in 0..KING {
                    t.blocks[owner][kind][victim_owner][victim] = t.pairs;
                    t.pairs += (0..64)
                        .map(|sq| {
                            let to = targets(&t.reach, owner, kind, sq, victim_owner, victim);
                            to.count_ones() as usize
                        })
                        .sum::<usize>();
                }
            }
        }
    }
    t
});

/// Squares where a piece makes an input with the one on `sq` that attacks it.
fn targets(
    reach: &[[[u64; 64]; 6]; 2],
    owner: usize,
    kind: usize,
    sq: usize,
    victim_owner: usize,
    victim: usize,
) -> u64 {
    let reach = reach[owner][kind][sq];
    match (kind == victim, owner == victim_owner) {
        _ if !USED[kind][victim] => 0,
        // The lower one is the attacker, except for pawns, where only one is.
        (true, true) if kind != 0 => reach & !((1 << sq) - 1),
        // The own one is the attacker.
        (true, false) if owner == 1 => 0,
        _ => reach,
    }
}

/// The pieces that one of `kind` on `sq` attacks.
fn attacked(owner: usize, kind: usize, sq: usize, occupied: u64) -> u64 {
    let t = &*TABLES;
    let directions = match kind {
        2 => 4..8,
        3 => 0..4,
        4 => 0..8,
        _ => return t.reach[owner][kind][sq] & occupied,
    };
    let mut found = 0;
    for d in directions {
        let ray = t.rays[d][sq] & occupied;
        if ray != 0 {
            found |= if d % 4 < 2 {
                ray & ray.wrapping_neg()
            } else {
                1 << (63 - ray.leading_zeros())
            };
        }
    }
    found
}

/// Number of the input for one piece attacking another, neither a king.
fn pair(
    owner: usize,
    kind: usize,
    from: usize,
    victim_owner: usize,
    victim: usize,
    to: usize,
) -> usize {
    let t = &*TABLES;
    let half = usize::from(kind == victim && kind != 0 && owner == victim_owner);
    let to_count = targets(&t.reach, owner, kind, from, victim_owner, victim) & ((1 << to) - 1);
    PAIRS_FROM
        + t.blocks[owner][kind][victim_owner][victim]
        + t.before[owner][kind][half][from]
        + to_count.count_ones() as usize
}

/// How one side sees the board.
#[derive(Clone, Copy)]
struct View {
    /// 1 for the side not to move, which owns what the other does not.
    swap: usize,
    /// What to change in a square's number to turn and mirror the board.
    flip: usize,
    /// Number of the first piece input for its king area.
    area: usize,
}

impl View {
    /// `king` is its own king as that side sees it, not yet mirrored.
    fn new(swap: usize, king: u8) -> View {
        let (file, rank) = (usize::from(king % 8), usize::from(king / 8));
        let mirror = if file > 3 { 7 } else { 0 };
        View {
            swap,
            flip: 56 * swap ^ mirror,
            area: PIECES * KING_AREA[4 * rank + (file ^ mirror)],
        }
    }

    fn piece(self, owner: usize, kind: usize, sq: usize) -> usize {
        384 * (owner ^ self.swap) + 64 * kind + (sq ^ self.flip)
    }

    /// Two pieces of one kind attack each other or neither does, except for pawns of
    /// one side. They count once, with the own or the lower one as the attacker.
    fn pair(self, attacker: (usize, usize, usize), victim: (usize, usize, usize)) -> usize {
        let see = |(owner, kind, sq)| (owner ^ self.swap, kind, sq ^ self.flip);
        let (mut a, mut b) = (see(attacker), see(victim));
        if mutual(attacker, victim) && (b.0, b.2) < (a.0, a.2) {
            (a, b) = (b, a);
        }
        pair(a.0, a.1, a.2, b.0, b.1, b.2)
    }
}

/// Whether two pawns, by owner and square, make an input of their own: they are on the
/// same or on neighbouring files, and neither attacks or protects the other.
fn near(a: (usize, usize), b: (usize, usize)) -> bool {
    let (df, dr) = (
        (a.1 % 8).abs_diff(b.1 % 8),
        (b.1 / 8) as i32 - (a.1 / 8) as i32,
    );
    let attack = |owner: usize, dr: i32| df == 1 && dr == 1 - 2 * owner as i32;
    a.1 != b.1 && df <= 1 && !attack(a.0, dr) && !attack(b.0, -dr)
}

/// Numbers of the pairs of pawns, each pawn as its square plus 64 for the other side's,
/// and how many there are.
static PAWN_PAIRS: LazyLock<(Vec<[usize; 128]>, usize)> = LazyLock::new(|| {
    let (mut numbers, mut count) = (vec![[0; 128]; 128], 0);
    let pawn = |n: usize| (n / 64, n % 64);
    for a in (0..128).filter(|n| (8..56).contains(&(n % 64))) {
        for b in (a + 1..128).filter(|n| (8..56).contains(&(n % 64))) {
            if near(pawn(a), pawn(b)) {
                (numbers[a][b], numbers[b][a]) = (count, count);
                count += 1;
            }
        }
    }
    (numbers, count)
});

fn mutual(a: (usize, usize, usize), b: (usize, usize, usize)) -> bool {
    a.1 == b.1 && (a.1 != 0 || a.0 != b.0)
}

/// The pieces, and every pair of which one attacks or defends the other.
#[derive(Clone, Copy)]
pub struct Inputs;

impl SparseInputType for Inputs {
    type RequiredDataType = ChessBoard;

    fn num_inputs(&self) -> usize {
        PAIRS_FROM + TABLES.pairs + PAWN_PAIRS.1
    }

    fn max_active(&self) -> usize {
        32 + MOST_PAIRS + MOST_PAWN_PAIRS
    }

    fn map_features<F: FnMut(usize, usize)>(&self, pos: &ChessBoard, mut f: F) {
        let occupied = pos.occ();
        let views = [View::new(0, pos.our_ksq()), View::new(1, pos.opp_ksq())];
        let mut board = [(0, 0); 64];
        for (piece, sq) in pos.into_iter() {
            board[usize::from(sq)] = (usize::from(piece >> 3), usize::from(piece & 7));
        }
        let mut pairs = 0;
        for (_, from) in pos.into_iter() {
            let from = usize::from(from);
            let (owner, kind) = board[from];
            let [own, other] = views.map(|v| v.piece(owner, kind, from));
            f(views[0].area + own, views[1].area + other);
            if kind == KING {
                continue;
            }
            let mut targets = attacked(owner, kind, from, occupied);
            while targets != 0 {
                let to = targets.trailing_zeros() as usize;
                targets &= targets - 1;
                let (attacker, victim) = ((owner, kind, from), (board[to].0, board[to].1, to));
                if victim.1 == KING
                    || !USED[kind][victim.1]
                    || mutual(attacker, victim) && to < from
                {
                    continue;
                }
                if pairs < MOST_PAIRS {
                    pairs += 1;
                    let [own, other] = views.map(|v| v.pair(attacker, victim));
                    f(own, other);
                }
            }
        }
        let mut pairs = 0;
        let pawns = || (0..64).filter(|&sq| occupied >> sq & 1 != 0 && board[sq].1 == 0);
        for a in pawns() {
            for b in pawns().filter(|&b| b > a) {
                let [one, two] = [a, b].map(|sq| (board[sq].0, sq));
                if near(one, two) && pairs < MOST_PAWN_PAIRS {
                    pairs += 1;
                    let [own, other] = views.map(|v| {
                        let see = |(owner, sq)| 64 * (owner ^ v.swap) + (sq ^ v.flip);
                        PAIRS_FROM + TABLES.pairs + PAWN_PAIRS.0[see(one)][see(two)]
                    });
                    f(own, other);
                }
            }
        }
    }

    fn shorthand(&self) -> String {
        self.num_inputs().to_string()
    }

    fn description(&self) -> String {
        "Pieces by king area, and what attacks them".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lists(pos: &ChessBoard) -> [Vec<usize>; 2] {
        let mut lists = [vec![], vec![]];
        Inputs.map_features(pos, |x, y| {
            assert!(x < Inputs.num_inputs() && y < Inputs.num_inputs());
            lists[0].push(x);
            lists[1].push(y);
        });
        for list in &mut lists {
            let n = list.len();
            list.sort();
            list.dedup();
            assert_eq!(list.len(), n);
        }
        lists
    }

    /// `pos` with every square's number changed by `flip` and the owners by `swap`.
    fn turned(pos: &ChessBoard, flip: u8, swap: u8) -> ChessBoard {
        let mut pieces: Vec<_> = pos.into_iter().map(|(p, s)| (s ^ flip, p ^ swap)).collect();
        pieces.sort();
        let mut new = ChessBoard::default();
        for (n, (s, p)) in pieces.into_iter().enumerate() {
            new.occ |= 1 << s;
            new.pcs[n / 2] |= p << (4 * (n % 2));
            match p {
                5 => new.ksq = s,
                13 => new.opp_ksq = s ^ 56,
                _ => {}
            }
        }
        new
    }

    /// Reads the first positions of the data file named by DATA.
    #[test]
    fn views_mirror_each_other() {
        let data = std::fs::read(std::env::var("DATA").unwrap()).unwrap();
        let (mut most, mut total, count) = (0, 0, 300_000);
        for r in data.as_chunks::<32>().0.iter().take(count) {
            let pos: ChessBoard = unsafe { std::mem::transmute(*r) };
            let [own, other] = lists(&pos);
            // The same from the other side, and with the files mirrored.
            assert_eq!(lists(&turned(&pos, 56, 8)), [other.clone(), own.clone()]);
            assert_eq!(lists(&turned(&pos, 7, 0)), [own.clone(), other]);
            most = most.max(own.len());
            total += own.len();
        }
        println!(
            "{} inputs, most {most}, average {}",
            Inputs.num_inputs(),
            total as f64 / count as f64
        );
    }
}
