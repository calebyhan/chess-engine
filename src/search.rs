//! Iterative-deepening alpha-beta search with quiescence.
//!
//! The main search looks positions up in the transposition table and tries the
//! table's move first, then captures by victim and attacker. Each further
//! addition is tested on its own.

use crate::bitboard::Bitboard;
use crate::exchange::exchange_below;
use crate::game::Game;
use crate::movegen::{MAX_MOVES, MoveList};
use crate::network::Evaluator;
use crate::position::Undo;
use crate::table::{Bound, Entry, Table};
use crate::time::Budget;
use crate::tune::*;
use crate::types::{Color, Move, PieceType, Square};
use std::cmp::Reverse;
use std::fmt;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub const MAX_PLY: usize = 128;
pub const MAX_DEPTH: u32 = 100;
/// Enough for a thread that searches `MAX_PLY` deep.
pub const STACK_BYTES: usize = 16 << 20;
const INFINITY: i32 = 32_000;
const HISTORY_LIMIT: i32 = 16_384;
/// The score in centipawns from which only finding the mate matters.
const DECIDED: i32 = 2_500;
/// Being mated in n plies scores -(MATE - n).
pub const MATE: i32 = 30_000;
/// Scores at least this far from zero are mates.
pub const MATE_BOUND: i32 = MATE - MAX_PLY as i32;

#[derive(Clone, Copy, Default, Debug)]
pub struct Limits {
    pub depth: Option<u32>,
    pub nodes: Option<u64>,
    pub budget: Budget,
    /// Turns off everything that skips or shortens the search of a move on a
    /// guess. The score is then exact for its depth, which tests rely on.
    pub full_width: bool,
}

/// The state after an iteration, or when the search was cut short.
pub struct Report<'a> {
    pub depth: u32,
    pub selective_depth: usize,
    pub score: i32,
    pub nodes: u64,
    pub elapsed: Duration,
    pub table_used: usize,
    pub pv: &'a [Move],
}

/// The body of a UCI `info` line.
impl fmt::Display for Report<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "depth {} seldepth {}", self.depth, self.selective_depth)?;
        if self.score.abs() >= MATE_BOUND {
            let plies = MATE - self.score.abs();
            write!(f, " score mate {}", (plies + 1) / 2 * self.score.signum())?;
        } else {
            write!(f, " score cp {}", self.score)?;
        }
        let nps = self.nodes as f64 / self.elapsed.as_secs_f64().max(1e-6);
        write!(
            f,
            " nodes {} nps {:.0} hashfull {} time {} pv",
            self.nodes,
            nps,
            self.table_used,
            self.elapsed.as_millis()
        )?;
        self.pv.iter().try_for_each(|m| write!(f, " {m}"))
    }
}

pub struct SearchResult {
    /// None only if there is no legal move.
    pub best: Option<Move>,
    /// From the last finished iteration.
    pub score: i32,
    pub depth: u32,
    pub nodes: u64,
}

/// Like `search`, with `threads` threads working on the same position. The
/// helpers only fill the shared table, which lets the first thread go deeper.
pub fn search_threads(
    threads: usize,
    game: Game,
    limits: Limits,
    table: &Table,
    start: Instant,
    stop: &AtomicBool,
    report: &mut dyn FnMut(&Report),
) -> SearchResult {
    if threads <= 1 {
        return search(game, limits, table, start, stop, report);
    }
    let finished = AtomicBool::new(false);
    std::thread::scope(|scope| {
        for _ in 1..threads {
            let game = game.clone();
            let finished = &finished;
            std::thread::Builder::new()
                .name("helper".into())
                .stack_size(STACK_BYTES)
                .spawn_scoped(scope, move || {
                    let limits = Limits {
                        depth: None,
                        nodes: None,
                        budget: Budget::default(),
                        ..limits
                    };
                    search(game, limits, table, start, finished, &mut |_| {});
                })
                .expect("could not start a helper thread");
        }
        let result = search(game, limits, table, start, stop, report);
        finished.store(true, Ordering::Relaxed);
        result
    })
}

/// Searches until a limit is reached or `stop` is set. Time counts from `start`.
pub fn search(
    game: Game,
    limits: Limits,
    table: &Table,
    start: Instant,
    stop: &AtomicBool,
    report: &mut dyn FnMut(&Report),
) -> SearchResult {
    let mut result = SearchResult {
        best: game.position().legal_moves().first().copied(),
        score: 0,
        depth: 0,
        nodes: 0,
    };
    if result.best.is_none() {
        return result;
    }
    let mut s = Searcher {
        evaluator: Evaluator::new(game.position(), MAX_PLY + 2),
        game,
        limits,
        table,
        start,
        stop,
        aborted: false,
        nodes: 0,
        selective_depth: 0,
        iteration: 0,
        lines: vec![Vec::new(); MAX_PLY + 2],
        root_score: 0,
        previous: Vec::new(),
        killers: [[None; 2]; MAX_PLY],
        memory: table.take_memory().unwrap_or_else(Memory::new),
        played: [None; MAX_PLY + 2],
        attacked: [Bitboard(0); MAX_PLY + 1],
        pawns: [0; MAX_PLY + 1],
        quiet_played: [None; MAX_PLY + 2],
        evals: [None; MAX_PLY],
        excluded: [None; MAX_PLY + 1],
        passed_at: None,
        reduced: [0; MAX_PLY + 2],
    };
    // How many iterations in a row have chosen the same move.
    let mut unchanged = 0usize;
    for depth in 1..=limits.depth.unwrap_or(MAX_DEPTH).clamp(1, MAX_DEPTH) {
        s.lines[0].clear();
        s.selective_depth = 0;
        s.iteration = depth;
        // The score rarely changes much, and a narrow window searches faster.
        let mut margin = window();
        let (mut alpha, mut beta) = (-INFINITY, INFINITY);
        if depth >= 5 && result.score.abs() < MATE_BOUND && !limits.full_width {
            alpha = result.score - margin;
            beta = result.score + margin;
        }
        let mut searched = depth;
        let score = loop {
            let score = s.negamax(alpha, beta, searched, 0, false);
            if s.aborted {
                break score;
            }
            margin *= 2;
            if score <= alpha {
                searched = depth;
                alpha = if margin > 500 {
                    -INFINITY
                } else {
                    score - margin
                };
            } else if score >= beta {
                // The move is good, so its exact score is worth less work.
                searched = (searched - 1).max(depth.saturating_sub(3)).max(1);
                beta = if margin > 500 {
                    INFINITY
                } else {
                    score + margin
                };
            } else {
                break score;
            }
        };
        let elapsed = start.elapsed();
        let mut send = |depth, score, pv| {
            report(&Report {
                depth,
                selective_depth: s.selective_depth,
                score,
                nodes: s.nodes,
                elapsed,
                table_used: table.permille_used(),
                pv,
            });
        };
        if s.aborted {
            // An unfinished iteration is still useful: it tried the old best
            // move first, so any move it settled on is at least as good.
            if let Some(&m) = s.lines[0].first() {
                result.best = Some(m);
                send(depth, s.root_score, &s.lines[0]);
            } else if depth > 1 {
                send(depth - 1, result.score, &s.previous);
            }
            break;
        }
        send(depth, score, &s.lines[0]);
        let best = s.lines[0].first().copied();
        unchanged = if best == result.best {
            unchanged + 1
        } else {
            0
        };
        let fallen = depth > 1 && score < result.score - 25;
        result.best = best;
        result.score = score;
        result.depth = depth;
        s.previous.clone_from(&s.lines[0]);
        // A choice that keeps changing or getting worse deserves more time.
        let doubt =
            [1.8, 1.4, 1.15, 1.0, 0.9, 0.8][unchanged.min(5)] * if fallen { 1.4 } else { 1.0 };
        if limits
            .budget
            .soft
            .is_some_and(|soft| elapsed >= soft.mul_f64(doubt))
        {
            break;
        }
    }
    result.nodes = s.nodes;
    table.keep_memory(s.memory);
    result
}

/// Pieces of both sides times squares.
const PIECE_SQUARES: usize = 2 * 6 * 64;
type Replies = [[i16; PIECE_SQUARES]; PIECE_SQUARES];

/// What a thread has learned about moves. The table keeps it for the next
/// search of the same game.
pub struct Memory {
    /// How often each quiet move has caused a cutoff, by side, from, whether
    /// the opponent attacks that square, to, and whether it attacks that.
    history: Box<[[[i32; 128]; 128]; 2]>,
    /// The same for a quiet move as an answer to the moves one, two and four plies
    /// before it. Each move is known by its piece and target square.
    replies: Box<[Replies; 3]>,
    /// The same for a quiet move while the pawns stand as they do.
    with_pawns: Box<[[i16; PIECE_SQUARES]; PAWNS]>,
    /// The same for a capture or promotion, by what it takes.
    captures: Box<[[i16; 8]; PIECE_SQUARES]>,
    /// How far search results have been from the evaluation, by side to move and
    /// a feature of the position: its pawns, then each side's other pieces.
    corrections: Box<[[[i16; CORRECTIONS]; 3]; 2]>,
    /// The same by the last two moves.
    line_corrections: Box<[[i16; PIECE_SQUARES]; PIECE_SQUARES]>,
    /// Recent results of the network. The upper 48 bits are those of the
    /// position's hash, the rest is the score.
    evals: Box<[u64; EVALS]>,
}

const EVALS: usize = 1 << 16;
/// Sets of pawns told apart by `with_pawns`.
const PAWNS: usize = 1 << 10;

impl Memory {
    fn new() -> Memory {
        // The replies are too large for the stack.
        let replies = vec![[[0; PIECE_SQUARES]; PIECE_SQUARES]; 3]
            .into_boxed_slice()
            .try_into()
            .expect("three tables");
        Memory {
            history: Box::new([[[0; 128]; 128]; 2]),
            replies,
            with_pawns: vec![[0; PIECE_SQUARES]; PAWNS]
                .into_boxed_slice()
                .try_into()
                .expect("as many as asked for"),
            captures: Box::new([[0; 8]; PIECE_SQUARES]),
            corrections: vec![[[0; CORRECTIONS]; 3]; 2]
                .into_boxed_slice()
                .try_into()
                .expect("two sides"),
            line_corrections: vec![[0; PIECE_SQUARES]; PIECE_SQUARES]
                .into_boxed_slice()
                .try_into()
                .expect("one for each move"),
            evals: vec![0; EVALS]
                .into_boxed_slice()
                .try_into()
                .expect("as many as asked for"),
        }
    }
}

const CORRECTIONS: usize = 1 << 14;
/// Units of `corrections` in a centipawn.
const CORRECTION_UNIT: i32 = 64;
/// The furthest a single correction can go.
const CORRECTION_LIMIT: i32 = 64 * CORRECTION_UNIT;

struct Searcher<'a> {
    game: Game,
    /// Follows every move made in `game` during the search.
    evaluator: Evaluator,
    limits: Limits,
    table: &'a Table,
    start: Instant,
    stop: &'a AtomicBool,
    aborted: bool,
    nodes: u64,
    selective_depth: usize,
    /// Depth at the root.
    iteration: u32,
    /// Best line found from each ply onwards.
    lines: Vec<Vec<Move>>,
    /// Score of `lines[0]`, which an unfinished iteration may have changed.
    root_score: i32,
    /// Best line of the last finished iteration.
    previous: Vec<Move>,
    /// The last two quiet moves that caused a cutoff at each ply.
    killers: [[Option<Move>; 2]; MAX_PLY],
    memory: Memory,
    /// The piece and target square of the move made at each ply, if any.
    played: [Option<usize>; MAX_PLY + 2],
    /// The squares that the opponent attacks at each ply.
    attacked: [Bitboard; MAX_PLY + 1],
    /// Where the pawns at each ply are kept in `with_pawns`.
    pawns: [usize; MAX_PLY + 1],
    /// Where the move made at each ply is kept in `history`, if it is quiet.
    quiet_played: [Option<(usize, usize)>; MAX_PLY + 2],
    /// The evaluation at each ply, or None in check.
    evals: [Option<i32>; MAX_PLY],
    /// The move left out at each ply while looking for an alternative to it.
    excluded: [Option<Move>; MAX_PLY + 1],
    /// By how much the search of the position at each ply is reduced.
    reduced: [u32; MAX_PLY + 2],
    /// The ply reached by passing the turn, where passing again is pointless.
    passed_at: Option<usize>,
}

/// Natural logarithms, times 128.
static LN: LazyLock<[i32; 64]> =
    LazyLock::new(|| std::array::from_fn(|n| ((n.max(1) as f64).ln() * 128.0) as i32));

/// How much to take off the first search of the quiet move at `index`, in 1024ths
/// of a ply. Grows slowly with depth and with how late the move comes.
fn late_move_reduction(depth: u32, index: usize, wide_window: bool) -> i32 {
    let product = LN[depth.min(63) as usize] * LN[index.min(63)] / 128;
    reduce_base() + product * reduce_growth() / 128 - i32::from(wide_window) * reduce_wide()
}

/// Moves a history towards `HISTORY_LIMIT` or its negative.
#[inline(always)]
fn learn(h: &mut i16, bonus: i32) {
    *h += (bonus - i32::from(*h) * bonus.abs() / HISTORY_LIMIT) as i16;
}

/// A tiny network that says how likely a reduced move is to beat the bound at full depth
/// after all. Its inputs are whole numbers in 128ths, first those that are the same for
/// all moves of a position, its weights are in 256ths.
#[repr(C)]
struct Chance {
    position: [[i16; CHANCE_HIDDEN]; 9],
    of_move: [[i16; CHANCE_HIDDEN]; 6],
    bias: [i16; CHANCE_HIDDEN],
    output: [i16; CHANCE_HIDDEN],
    output_bias: i16,
}

/// Minus the average over the examples it learned from, in 1024ths.
const USUAL_ODDS: i32 = 8_704;
const CHANCE_HIDDEN: usize = 8;
// SAFETY: any bytes are valid integers, and `transmute` checks the size.
static CHANCE: Chance = unsafe { std::mem::transmute(*include_bytes!("../networks/chance.bin")) };

impl Chance {
    /// The part of the hidden layer that is the same for all moves of a position.
    fn start(&self, inputs: [i32; 9]) -> [i32; CHANCE_HIDDEN] {
        let mut hidden = self.bias.map(|w| i32::from(w) * 128);
        add_inputs(&mut hidden, &inputs, &self.position);
        hidden
    }

    /// The logarithm of the odds, in 1024ths.
    #[inline]
    fn finish(&self, mut hidden: [i32; CHANCE_HIDDEN], inputs: [i32; 6]) -> i32 {
        add_inputs(&mut hidden, &inputs, &self.of_move);
        let sum: i32 = hidden
            .iter()
            .zip(&self.output)
            .map(|(&h, &w)| (h.max(0) >> 8) * i32::from(w))
            .sum();
        sum / 32 + i32::from(self.output_bias)
    }
}

#[inline(always)]
fn add_inputs(hidden: &mut [i32; CHANCE_HIDDEN], inputs: &[i32], weights: &[[i16; CHANCE_HIDDEN]]) {
    for (&x, weights) in inputs.iter().zip(weights) {
        for (h, &w) in hidden.iter_mut().zip(weights) {
            *h += x * i32::from(w);
        }
    }
}

/// `value` as an input of `CHANCE`, where `one` counts as 1, up to 3 either way.
#[inline(always)]
fn scaled(value: i32, one: i32) -> i32 {
    (value.clamp(-3 * one, 3 * one) * 128) / one
}

/// The first of the highest ranks from `start` on.
#[inline]
fn best_index(ranks: &[i32], start: usize) -> usize {
    let mut best = start;
    for i in start + 1..ranks.len() {
        if ranks[i] > ranks[best] {
            best = i;
        }
    }
    best
}

/// Whether a move changes material: a capture or a promotion.
#[inline(always)]
fn is_forcing(m: Move) -> bool {
    m.is_capture() || m.promotion().is_some()
}

impl Searcher<'_> {
    #[inline(always)]
    fn make(&mut self, m: Move) -> Undo {
        self.evaluator.make(self.game.position(), m);
        self.game.make(m)
    }

    #[inline(always)]
    fn unmake(&mut self, m: Move, undo: Undo) {
        self.game.unmake(m, undo);
        self.evaluator.unmake();
    }

    /// Centipawns for the side to move.
    #[inline]
    fn evaluate(&mut self, ply: usize) -> i32 {
        let (eval, correction) = self.evaluate_parts(ply);
        eval + correction
    }

    /// What the network says, and how much to correct it.
    #[inline]
    fn evaluate_parts(&mut self, ply: usize) -> (i32, i32) {
        // Transpositions and repeated searches ask for the same positions again.
        let hash = self.game.position().hash();
        let slot = &mut self.memory.evals[hash as usize % EVALS];
        let eval = if *slot >> 16 == hash >> 16 {
            i32::from(*slot as i16)
        } else {
            let eval = self.evaluator.evaluate(self.game.position());
            *slot = hash >> 16 << 16 | u64::from(eval as i16 as u16);
            eval
        };
        if self.limits.full_width {
            return (eval, 0);
        }
        // The fewer pieces are left, the more likely is a draw.
        let pos = self.game.position();
        let count = |kind| {
            (pos.pieces(Color::White, kind).count() + pos.pieces(Color::Black, kind).count()) as i32
        };
        let material = 3 * (count(PieceType::Knight) + count(PieceType::Bishop))
            + 5 * count(PieceType::Rook)
            + 9 * count(PieceType::Queen);
        let eval = eval * (900 + 3 * material) / 1024;
        let side = self.game.position().side_to_move().index();
        let sum: i32 = self
            .correction_keys()
            .into_iter()
            .zip(&self.memory.corrections[side])
            .zip([correct_pawns(), correct_pieces(), correct_pieces()])
            .map(|((key, table), weight)| i32::from(table[key]) * weight)
            .sum();
        let line = self
            .last_two_moves(ply)
            .map_or(0, |(a, b)| i32::from(self.memory.line_corrections[a][b]));
        let correction = (sum + line * correct_line()) / (128 * CORRECTION_UNIT);
        (eval, correction)
    }

    #[inline(always)]
    fn last_two_moves(&self, ply: usize) -> Option<(usize, usize)> {
        if ply < 2 {
            return None;
        }
        Some((self.played[ply - 2]?, self.played[ply - 1]?))
    }

    /// Where the position is kept in each table of `corrections`.
    #[inline]
    fn correction_keys(&self) -> [usize; 3] {
        const MIX: [u64; 5] = [
            0x9e37_79b9_7f4a_7c15,
            0xbf58_476d_1ce4_e5b9,
            0x94d0_49bb_1331_11eb,
            0xd6e8_feb8_6659_fd93,
            0xff51_afd7_ed55_8ccd,
        ];
        let pos = self.game.position();
        let mix = |boards: &mut dyn Iterator<Item = u64>| {
            let sum = boards.zip(MIX).fold(0u64, |sum, (board, mix)| {
                (sum ^ board).wrapping_mul(mix).rotate_left(29)
            });
            (sum.wrapping_mul(MIX[0]) >> 50) as usize
        };
        let pieces = |color| {
            mix(&mut [
                PieceType::Knight,
                PieceType::Bishop,
                PieceType::Rook,
                PieceType::Queen,
                PieceType::King,
            ]
            .into_iter()
            .map(|kind| pos.pieces(color, kind).0))
        };
        [
            mix(&mut [Color::White, Color::Black]
                .into_iter()
                .map(|color| pos.pieces(color, PieceType::Pawn).0)),
            pieces(Color::White),
            pieces(Color::Black),
        ]
    }

    /// Learns that the search found `score` where the evaluation said `eval`.
    fn adjust_corrections(&mut self, score: i32, eval: i32, depth: u32, ply: usize) {
        let side = self.game.position().side_to_move().index();
        let keys = self.correction_keys();
        let bonus = ((score - eval) * CORRECTION_UNIT * depth as i32 * correction_rate() / 1024)
            .clamp(-CORRECTION_LIMIT / 4, CORRECTION_LIMIT / 4);
        for (key, table) in keys.into_iter().zip(&mut self.memory.corrections[side]) {
            let c = i32::from(table[key]);
            table[key] = (c + bonus - c * bonus.abs() / CORRECTION_LIMIT) as i16;
        }
        if let Some((a, b)) = self.last_two_moves(ply) {
            let slot = &mut self.memory.line_corrections[a][b];
            let c = i32::from(*slot);
            *slot = (c + bonus - c * bonus.abs() / CORRECTION_LIMIT) as i16;
        }
    }

    /// Counts a node and decides whether to give up. The clock is read only
    /// every 1024 nodes, which is well under a millisecond.
    #[inline(always)]
    fn enter(&mut self, ply: usize) -> bool {
        self.nodes += 1;
        self.selective_depth = self.selective_depth.max(ply);
        if self.limits.nodes.is_some_and(|n| self.nodes > n) {
            self.aborted = true;
        }
        if self.nodes & 1023 == 0 {
            let late = |hard| self.start.elapsed() >= hard;
            if self.stop.load(Ordering::Relaxed) || self.limits.budget.hard.is_some_and(late) {
                self.aborted = true;
            }
        }
        self.aborted
    }

    /// Makes `m` followed by the best line of the next ply the line at `ply`.
    fn record_line(&mut self, m: Move, ply: usize) {
        let (head, tail) = self.lines.split_at_mut(ply + 1);
        head[ply].clear();
        head[ply].push(m);
        head[ply].extend_from_slice(&tail[0]);
    }

    /// The score when the side to move has no legal move.
    fn no_moves_score(&self, ply: usize) -> i32 {
        if self.game.position().checkers().is_empty() {
            0
        } else {
            ply as i32 - MATE
        }
    }

    /// Rank of a capture or promotion, always above zero: most valuable victim first, then least
    /// valuable attacker. A promotion counts as winning the new piece.
    fn capture_rank(&self, m: Move) -> usize {
        let pos = self.game.position();
        let value = |piece: Option<PieceType>| piece.map_or(0, |p| p.index() + 1);
        // En passant lands on an empty square, but the victim is a pawn.
        let victim = value(pos.piece_on(m.to())).max(usize::from(m.is_capture()));
        (victim + value(m.promotion())) * 8 - value(pos.piece_on(m.from()))
    }

    /// Rank of a move in the main search: the table's move, then captures and
    /// promotions, then killers, then the rest by history.
    fn move_rank(&self, m: Move, first: Option<Move>, ply: usize) -> i32 {
        const CAPTURE: i32 = 1_000_000;
        const KILLER: i32 = 900_000;
        if Some(m) == first {
            2_000_000
        } else if is_forcing(m) {
            CAPTURE + self.capture_order(m)
        } else if self.killers[ply][0] == Some(m) {
            KILLER + 1
        } else if self.killers[ply][1] == Some(m) {
            KILLER
        } else {
            self.quiet_history(m, ply)
        }
    }

    /// Where a move of the side to move is kept in `replies`.
    #[inline(always)]
    fn piece_square(&self, m: Move) -> usize {
        let pos = self.game.position();
        let piece = pos.piece_on(m.from()).map_or(0, |p| p.index());
        (pos.side_to_move().index() * 6 + piece) * 64 + m.to().index()
    }

    /// The moves one, two and four plies before `ply`, with the table for each.
    #[inline(always)]
    fn earlier_moves(&self, ply: usize) -> impl Iterator<Item = (usize, usize)> + use<> {
        let before = |plies: usize| {
            if ply >= plies {
                self.played[ply - plies]
            } else {
                None
            }
        };
        [before(1), before(2), before(4)]
            .into_iter()
            .enumerate()
            .filter_map(|(table, played)| Some((table, played?)))
    }

    /// Where a move is kept in `history`.
    #[inline(always)]
    fn history_squares(&self, m: Move, ply: usize) -> (usize, usize) {
        let index =
            |sq: Square| sq.index() + 64 * (self.attacked[ply].0 >> sq.index() & 1) as usize;
        (index(m.from()), index(m.to()))
    }

    /// How well a quiet move has done before, here, as an answer and with these pawns.
    #[inline]
    fn quiet_history(&self, m: Move, ply: usize) -> i32 {
        let side = self.game.position().side_to_move().index();
        let own = self.piece_square(m);
        let (from, to) = self.history_squares(m, ply);
        let weights = [history_answer(), history_follow(), history_earlier()];
        let replies: i32 = self
            .earlier_moves(ply)
            .map(|(table, played)| {
                i32::from(self.memory.replies[table][played][own]) * weights[table]
            })
            .sum();
        let with_pawns = i32::from(self.memory.with_pawns[self.pawns[ply]][own]);
        (self.memory.history[side][from][to] * history_plain()
            + replies
            + with_pawns * history_pawns())
            / 128
    }

    /// Moves a quiet move's history towards `HISTORY_LIMIT` or its negative.
    /// The closer it already is, the less it moves.
    fn adjust_history(&mut self, m: Move, bonus: i32, ply: usize) {
        let side = self.game.position().side_to_move().index();
        let squares = self.history_squares(m, ply);
        self.adjust_history_at(side, squares, self.piece_square(m), bonus, ply);
    }

    fn adjust_history_at(
        &mut self,
        side: usize,
        (from, to): (usize, usize),
        own: usize,
        bonus: i32,
        ply: usize,
    ) {
        let h = &mut self.memory.history[side][from][to];
        *h += bonus - *h * bonus.abs() / HISTORY_LIMIT;
        for (table, played) in self.earlier_moves(ply) {
            learn(&mut self.memory.replies[table][played][own], bonus);
        }
        learn(&mut self.memory.with_pawns[self.pawns[ply]][own], bonus);
    }

    /// What a capture or promotion takes, as an index into `captures`.
    #[inline(always)]
    fn taken(&self, m: Move) -> usize {
        let victim = self.game.position().piece_on(m.to());
        victim.map_or(usize::from(m.is_capture()), |p| p.index() + 1)
    }

    /// Order of captures: by rank, and by how they have done before.
    #[inline(always)]
    fn capture_order(&self, m: Move) -> i32 {
        let learned = i32::from(self.memory.captures[self.piece_square(m)][self.taken(m)]);
        self.capture_rank(m) as i32 * 128 + learned * capture_learned() / 1024
    }

    /// Learns which of the captures in `tried` did well: `best`, if it is one, and no other.
    fn reward_captures(&mut self, best: Move, tried: &[Move], depth: u32) {
        let square = (depth * depth) as i32;
        let mut adjust = |m: Move, bonus| {
            let (own, taken) = (self.piece_square(m), self.taken(m));
            learn(&mut self.memory.captures[own][taken], bonus);
        };
        if is_forcing(best) {
            adjust(best, (square * reward()).min(reward_limit()));
        }
        let penalty = (square * penalty()).min(penalty_limit());
        for &m in tried.iter().filter(|&&m| is_forcing(m)) {
            adjust(m, -penalty);
        }
    }

    /// Learns from a quiet move that refuted the opponent's last move, and from
    /// the quiet moves in `failed` that were tried first and did not.
    fn reward_quiet(&mut self, m: Move, failed: &[Move], depth: u32, ply: usize) {
        let square = (depth * depth) as i32;
        self.adjust_history(m, (square * reward()).min(reward_limit()), ply);
        let penalty = (square * penalty()).min(penalty_limit());
        for &f in failed.iter().filter(|&&f| !is_forcing(f)) {
            self.adjust_history(f, -penalty, ply);
        }
        if self.killers[ply][0] != Some(m) {
            self.killers[ply][1] = self.killers[ply][0];
            self.killers[ply][0] = Some(m);
        }
    }

    /// Best score for the side to move. Meaningless once `aborted` is set.
    /// `refute` tells that some move here is expected to reach `beta`.
    fn negamax(&mut self, mut alpha: i32, beta: i32, depth: u32, ply: usize, refute: bool) -> i32 {
        self.lines[ply].clear();
        if ply > 0 && self.game.is_search_repetition(ply) {
            return 0;
        }
        if depth == 0 || ply >= MAX_PLY {
            return self.quiesce(alpha, beta, ply);
        }
        if self.enter(ply) {
            return 0;
        }
        if ply > 0 && self.game.position().has_insufficient_material() {
            return 0;
        }

        // Stored scores know nothing of repetitions, so look for one before using
        // them. A side that is behind can take the draw.
        if ply > 0 && alpha < 0 && self.game.can_repeat(ply) {
            alpha = 0;
            if alpha >= beta {
                return 0;
            }
        }

        let hash = self.game.position().hash();
        let entry = self.table.get(hash, ply);
        // Stored scores know nothing of the fifty-move rule, so distrust them
        // when it is near.
        let excluded = self.excluded[ply];
        if let Some(e) = entry
            && ply > 0
            && excluded.is_none()
            && e.depth >= depth
            && self.game.position().halfmove_clock() < 90
        {
            let decided = match e.bound {
                Bound::Exact => true,
                Bound::Lower => e.score >= beta,
                Bound::Upper => e.score <= alpha,
            };
            if decided {
                return e.score;
            }
        }

        // Without a move to try first the search is slow, and the position has
        // not mattered so far. Next time there will be one.
        let depth =
            if depth >= 4 && !self.limits.full_width && entry.is_none_or(|e| e.best.is_none()) {
                depth - 1
            } else {
                depth
            };

        let pos = self.game.position();
        let side = pos.side_to_move();
        let in_check = !pos.checkers().is_empty();
        // Everything below that cuts corners is for null windows only, and stops
        // when the game is decided, so as not to miss the mate.
        let selective = beta - alpha == 1
            && !in_check
            && beta.abs() < DECIDED
            && !self.limits.full_width
            && excluded.is_none();

        // What an earlier search found here is a better guess than the
        // evaluation.
        let mut guess = 0;
        if selective {
            guess = self.evaluate(ply);
            if let Some(e) = entry
                && e.score.abs() < MATE_BOUND
                && match e.bound {
                    Bound::Exact => true,
                    Bound::Lower => e.score > guess,
                    Bound::Upper => e.score < guess,
                }
            {
                guess = e.score;
            }
        }

        // Whether things have got better since our last move. If so, be readier
        // to believe a high score.
        let mut unsure = 0;
        self.evals[ply] = if in_check {
            None
        } else {
            let (eval, correction) = self.evaluate_parts(ply);
            unsure = correction.abs();
            Some(eval + correction)
        };
        // A quiet move that changed the evaluation more than expected says so at once.
        if ply >= 1
            && !self.limits.full_width
            && excluded.is_none()
            && let Some((from, to)) = self.quiet_played[ply - 1]
            && let Some(now) = self.evals[ply]
            && let Some(before) = self.evals[ply - 1]
        {
            let gain =
                (-(now + before) * credit_gain() / 16).clamp(-credit_limit(), credit_limit());
            let h = &mut self.memory.history[side.index() ^ 1][from][to];
            *h += gain - *h * gain.abs() / HISTORY_LIMIT;
        }
        let improving = match self.evals[ply] {
            Some(now) if ply >= 2 => self.evals[ply - 2].is_some_and(|before| now > before),
            _ => false,
        };

        // The move here was reduced as a poor one. If it has not made things worse for
        // the opponent, look deeper after all, and less so if it plainly has.
        let reduced = std::mem::take(&mut self.reduced[ply]);
        let mut depth = depth;
        if selective
            && reduced >= 2
            && let Some(now) = self.evals[ply]
            && let Some(before) = self.evals[ply - 1]
        {
            if reduced >= 3 && now <= -before {
                depth += 1;
            } else if depth >= 2 && now + before > hindsight_less() {
                depth -= 1;
            }
        }

        // So far ahead that the opponent is unlikely to catch up in the few
        // plies left.
        if selective && depth <= 9 {
            // Whether the opponent's last move has not kept up what we saw then.
            let slipped = ply >= 1
                && matches!((self.evals[ply], self.evals[ply - 1]), (Some(now), Some(before)) if now > -before + 10);
            let margin = far_ahead() * depth as i32
                - i32::from(improving) * ahead_improving()
                - i32::from(slipped) * ahead_slipped();
            if guess - margin >= beta {
                // Certain only of being ahead, not of how far.
                return beta + (guess - beta) * ahead_trust() / 1024;
            }
        }

        // So far behind that only a capture could help, so look at those alone.
        if selective
            && depth <= 5
            && guess + far_behind_base() + far_behind_growth() * (depth * depth) as i32 <= alpha
        {
            let score = self.quiesce(alpha, beta, ply);
            if self.aborted || score <= alpha {
                return score;
            }
        }

        // If passing the turn is already good enough, a real move surely is.
        // Not so with only pawns left, where having to move can lose.
        if selective
            && depth >= 3
            && self.passed_at != Some(ply)
            && self.game.position().has_pieces(side)
            && guess >= beta
        {
            let ahead = (guess - beta).max(0) * null_move_ahead();
            let take = null_move_base() + depth as i32 * null_move_depth() + ahead;
            let reduced = depth.saturating_sub((take / 1024) as u32);
            self.played[ply] = None;
            self.quiet_played[ply] = None;
            let undo = self.game.make_null();
            self.passed_at = Some(ply + 1);
            let score = -self.negamax(-beta, -beta + 1, reduced, ply + 1, !refute);
            self.passed_at = None;
            self.game.unmake_null(undo);
            if self.aborted {
                return 0;
            }
            if score >= beta {
                // A mate found after passing is not proven.
                return if score >= MATE_BOUND { beta } else { score };
            }
        }

        // If a capture beats even a higher bound in a shallower search, a full
        // one will hardly say otherwise.
        let high = beta + high_capture();
        if selective
            && depth >= 5
            && high < MATE_BOUND
            && entry.is_none_or(|e| e.depth + 3 < depth || e.score >= high)
        {
            let mut captures = self.game.position().forcing_moves();
            captures.sort_unstable_by_key(|&m| Reverse(self.capture_rank(m)));
            let need = high - guess;
            for &m in captures.iter() {
                if exchange_below(self.game.position(), m, need) {
                    continue;
                }
                self.played[ply] = Some(self.piece_square(m));
                self.quiet_played[ply] = None;
                let undo = self.make(m);
                let mut score = -self.quiesce(-high, 1 - high, ply + 1);
                if score >= high && !self.aborted {
                    score = -self.negamax(-high, 1 - high, depth - 4, ply + 1, !refute);
                }
                self.unmake(m, undo);
                if self.aborted {
                    return 0;
                }
                if score >= high {
                    let entry = Entry {
                        best: Some(m),
                        score,
                        depth: depth - 3,
                        bound: Bound::Lower,
                    };
                    self.table.put(hash, ply, entry);
                    return score;
                }
            }
        }

        // If every alternative to the table's move is clearly worse, that move
        // decides the position, so look one ply further after it.
        let mut only_move = None;
        let mut more = 0;
        let mut less = None;
        if let Some(e) = entry
            && let Some(m) = e.best
            && excluded.is_none()
            && ply > 0
            && ply < 2 * self.iteration as usize
            && depth >= 7
            && e.depth + 3 >= depth
            && e.bound != Bound::Upper
            && e.score.abs() < MATE_BOUND
            && !self.limits.full_width
        {
            let target = e.score - (singular_margin() * depth as i32) / 64;
            self.excluded[ply] = Some(m);
            let score = self.negamax(target - 1, target, (depth - 1) / 2, ply, refute);
            self.excluded[ply] = None;
            self.lines[ply].clear();
            if self.aborted {
                return 0;
            }
            if score < target {
                only_move = Some(m);
                let far_worse = beta - alpha == 1 && score < target - singular_twice();
                more = 1 + u32::from(far_worse);
            } else if target >= beta {
                // Several moves are good enough.
                return target;
            } else if e.score >= beta {
                // Others may do as well, so this one needs less care.
                less = Some(m);
            }
        }

        let mut moves = self.game.position().legal_moves();
        if moves.is_empty() {
            return self.no_moves_score(ply);
        }
        self.attacked[ply] = self.game.position().attacked_by(side.flip());
        self.pawns[ply] = self.correction_keys()[0] % PAWNS;
        // Checked after mate, which takes priority over the fifty-move rule.
        if ply > 0 && self.game.position().halfmove_clock() >= 100 {
            return 0;
        }

        // At the root, the last iteration's choice must come first, so that an
        // unfinished iteration cannot settle on something worse.
        let first = match self.previous.first() {
            Some(&m) if ply == 0 => Some(m),
            _ => entry.and_then(|e| e.best),
        };
        let capture_first = first.is_some_and(is_forcing);
        let mut ranks = [0; MAX_MOVES];
        for (i, (rank, &m)) in ranks.iter_mut().zip(moves.iter()).enumerate() {
            // Among equals the first generated goes first.
            *rank = self.move_rank(m, first, ply) * 256 - i as i32;
        }

        let original_alpha = alpha;
        // So far behind that a quiet move is unlikely to catch up.
        let hope = if selective && depth <= 7 {
            guess + hopeless_base() + hopeless_depth() * depth as i32
        } else {
            INFINITY
        };
        let hopeless = hope <= alpha;
        let reduce = depth >= 3 && !in_check && !self.limits.full_width;
        let mut best = -INFINITY;
        let mut best_move = None;
        let mut quiet_rank = 0;
        // Worked out for the first move that asks for its chance.
        let mut chance = None;
        for i in 0..moves.len() {
            // Most nodes need only the first few moves in order.
            let next = best_index(&ranks[..moves.len()], i);
            ranks.swap(i, next);
            moves.swap(i, next);
            let m = moves[i];
            // Quiet moves that have kept failing, and at low depth those that
            // come after many others.
            if selective && depth <= 8 && best > -MATE_BOUND && !is_forcing(m) {
                let depth = depth as i32;
                let failing = self.quiet_history(m, ply) < -hopeless_history() * depth;
                if failing || i as i32 * 16 >= late_base() + late_growth() * depth * depth {
                    continue;
                }
            }
            if Some(m) == excluded {
                continue;
            }
            let next_depth =
                depth - 1 + more * u32::from(Some(m) == only_move) - 2 * u32::from(Some(m) == less);
            // Moves that just lose material, by more at higher depth.
            if selective
                && depth <= 8
                && best > -MATE_BOUND
                && exchange_below(
                    self.game.position(),
                    m,
                    if is_forcing(m) {
                        -losing_capture() * depth as i32
                    } else {
                        -losing_quiet() * (depth * depth) as i32
                    },
                )
            {
                continue;
            }
            self.played[ply] = Some(self.piece_square(m));
            self.quiet_played[ply] = (!is_forcing(m)).then(|| self.history_squares(m, ply));
            // Captures that lose material are as doubtful as quiet moves.
            let losing =
                reduce && i >= 3 && is_forcing(m) && exchange_below(self.game.position(), m, 0);
            if reduce && is_forcing(m) {
                quiet_rank = 0;
            }
            if reduce && !is_forcing(m) {
                quiet_rank = self.quiet_history(m, ply);
            }
            let undo = self.make(m);
            if depth > 1 {
                self.table.prefetch(self.game.position().hash());
            }
            // At least one move is always searched, so the score means something.
            if hopeless
                && i > 0
                && best > -MATE_BOUND
                && !is_forcing(m)
                && self.game.position().checkers().is_empty()
            {
                self.unmake(m, undo);
                // The skipped move might be worth this much.
                best = best.max(hope);
                continue;
            }
            // Once a good move is known, the others need only be shown to be no
            // better, which a window of one point does cheaply.
            let mut score = alpha + 1;
            if i > 0 {
                // Late quiet moves are rarely best, so look less deeply first.
                let from = if beta - original_alpha == 1 { 1 } else { 3 };
                let reduction = if reduce && (losing || i >= from && !is_forcing(m)) {
                    let quiet_check = !self.game.position().checkers().is_empty();
                    if quiet_check {
                        0
                    } else {
                        // Moves that have done well before deserve more.
                        // If the first moves did not refute, probably none will.
                        let take = late_move_reduction(depth, i, beta - original_alpha > 1)
                            + i32::from(refute) * reduce_refute()
                            - quiet_rank * reduce_history() / 1024
                            + i32::from(!improving) * reduce_falling()
                            // If a capture is best here, quiet moves rarely are.
                            + i32::from(capture_first && !is_forcing(m)) * reduce_capture_first()
                            // Where the evaluation is often wrong, look closer.
                            - unsure * reduce_unsure();
                        let take = if depth >= 4 && learned_share() != 0 {
                            let yes = |x: bool| 128 * i32::from(x);
                            let hidden = *chance.get_or_insert_with(|| {
                                let known = entry.map_or(0, |e| e.depth as i32);
                                CHANCE.start([
                                    LN[depth.min(63) as usize],
                                    yes(beta - original_alpha > 1),
                                    yes(refute),
                                    yes(improving),
                                    yes(capture_first),
                                    scaled(unsure, 32),
                                    128 * known / depth as i32,
                                    yes(entry.is_none()),
                                    4 * self.game.position().occupied().count() as i32,
                                ])
                            });
                            // The next search asks for this evaluation too, and remembers it.
                            let after = -self.evaluate(ply + 1);
                            let now = self.evals[ply].unwrap_or(alpha);
                            let odds = CHANCE.finish(
                                hidden,
                                [
                                    LN[i.min(63)],
                                    scaled(quiet_rank, 8192),
                                    yes(losing),
                                    scaled(now - alpha, 200),
                                    scaled(after - alpha, 200),
                                    yes(self.killers[ply].contains(&Some(m))),
                                ],
                            );
                            let learned = learned_base()
                                - (odds.clamp(-16 << 10, 2 << 10) + USUAL_ODDS) * learned_slope()
                                    / 1024;
                            (take * (1024 - learned_share()) + learned * learned_share()) / 1024
                        } else {
                            take
                        };
                        (take / 1024).clamp(0, depth as i32 - 2) as u32
                    }
                } else {
                    0
                };
                let null = -alpha - 1;
                self.reduced[ply + 1] = reduction;
                score = -self.negamax(null, -alpha, depth - 1 - reduction, ply + 1, true);
                self.reduced[ply + 1] = 0;
                if reduction > 0 && score > alpha && !self.aborted {
                    // Look deeper if it did much better, less if it just did.
                    let next = depth - 1
                        + u32::from(score > best + deeper_after() && best > -MATE_BOUND)
                        - u32::from(score < best + shallower_below() && depth > 3);
                    if next > depth - 1 - reduction {
                        score = -self.negamax(null, -alpha, next, ply + 1, !refute);
                    }
                }
            }
            if i == 0 || (score > alpha && score < beta && !self.aborted) {
                let next = beta - original_alpha == 1 && !refute;
                score = -self.negamax(-beta, -alpha, next_depth, ply + 1, next);
            }
            self.unmake(m, undo);
            if self.aborted {
                return 0;
            }
            if score > best {
                best = score;
                if score > alpha {
                    alpha = score;
                    best_move = Some(m);
                    self.record_line(m, ply);
                    if ply == 0 {
                        self.root_score = score;
                    }
                    if score >= beta {
                        if !is_forcing(m) {
                            // Winning by a lot says more about the move.
                            let clear = u32::from(best > beta + clear_win());
                            self.reward_quiet(m, &moves[..i], depth + clear, ply);
                        }
                        self.reward_captures(m, &moves[..i], depth);
                        break;
                    }
                }
            }
        }
        // Nothing here answers the opponent's last move, so it was a good one.
        if best <= original_alpha
            && ply >= 1
            && excluded.is_none()
            && !self.limits.full_width
            && let (Some(squares), Some(own)) = (self.quiet_played[ply - 1], self.played[ply - 1])
        {
            let square = (depth * depth) as i32;
            let bonus = (square * reward()).min(reward_limit()) * reward_unanswered() / 1024;
            self.adjust_history_at(side.index() ^ 1, squares, own, bonus, ply - 1);
        }
        if excluded.is_some() {
            // No other move is as bad as can be.
            return best.max(-MATE_BOUND);
        }
        let bound = if best >= beta {
            Bound::Lower
        } else if best > original_alpha {
            Bound::Exact
        } else {
            Bound::Upper
        };
        if !in_check
            && !self.limits.full_width
            && best.abs() < MATE_BOUND
            && best_move.is_none_or(|m| !is_forcing(m))
        {
            let eval = self.evaluate(ply);
            // A bound says nothing if the evaluation already satisfies it.
            let informative = match bound {
                Bound::Exact => true,
                Bound::Lower => best > eval,
                Bound::Upper => best < eval,
            };
            if informative {
                self.adjust_corrections(best, eval, depth, ply);
            }
        }
        let entry = Entry {
            best: best_move,
            score: best,
            depth,
            bound,
        };
        self.table.put(hash, ply, entry);
        best
    }

    /// Plays out captures and promotions, and every reply to a check, so that
    /// only quiet positions are evaluated.
    ///
    /// Stalemate goes unnoticed here. Finding it would take every quiet move at
    /// every node, and most nodes are done after one look at the score.
    fn quiesce(&mut self, mut alpha: i32, beta: i32, ply: usize) -> i32 {
        self.lines[ply].clear();
        if self.enter(ply) {
            return 0;
        }
        let pos = self.game.position();
        if pos.has_insufficient_material() {
            return 0;
        }
        let in_check = !pos.checkers().is_empty();
        let mut moves = if in_check {
            pos.legal_moves()
        } else {
            MoveList::new()
        };
        if in_check && moves.is_empty() {
            return self.no_moves_score(ply);
        }
        if pos.halfmove_clock() >= 100 {
            return 0;
        }
        if ply >= MAX_PLY {
            return self.evaluate(ply);
        }

        // Anything the table knows here was searched at least as deep.
        let hash = self.game.position().hash();
        let entry = if self.limits.full_width {
            None
        } else {
            self.table.get(hash, ply)
        };
        if let Some(e) = entry
            && beta - alpha == 1
            && self.game.position().halfmove_clock() < 90
            && match e.bound {
                Bound::Exact => true,
                Bound::Lower => e.score >= beta,
                Bound::Upper => e.score <= alpha,
            }
        {
            return e.score;
        }

        let mut best = -INFINITY;
        if !in_check {
            // The side to move can usually do at least as well by not capturing.
            best = self.evaluate(ply);
            // What the table knows is a better guess.
            if let Some(e) = entry
                && e.score.abs() < MATE_BOUND
                && match e.bound {
                    Bound::Exact => true,
                    Bound::Lower => e.score > best,
                    Bound::Upper => e.score < best,
                }
            {
                best = e.score;
            }
            if best >= beta {
                return best;
            }
            alpha = alpha.max(best);
            moves = self.game.position().forcing_moves();
        }
        let stand = best;
        let mut best_move = None;
        // Forcing moves go to the front. Only in check are there others.
        let mut forcing = 0;
        for i in 0..moves.len() {
            if is_forcing(moves[i]) {
                moves.swap(forcing, i);
                forcing += 1;
            }
        }
        moves[..forcing].sort_unstable_by_key(|&m| Reverse(self.capture_order(m)));
        if let Some(known) = entry.and_then(|e| e.best)
            && let Some(at) = moves.iter().position(|&m| m == known)
        {
            moves[..=at].rotate_right(1);
        }
        for &m in moves.iter() {
            // A capture that wins nothing does not catch up from far behind.
            if !in_check && !self.limits.full_width && beta.abs() < MATE_BOUND {
                let hope = stand + capture_hope();
                if hope <= alpha && exchange_below(self.game.position(), m, 1) {
                    best = best.max(hope);
                    continue;
                }
            }
            // A capture that loses material rarely beats standing still.
            if !in_check && !self.limits.full_width && exchange_below(self.game.position(), m, 0) {
                continue;
            }
            self.played[ply] = Some(self.piece_square(m));
            let undo = self.make(m);
            let score = -self.quiesce(-beta, -alpha, ply + 1);
            self.unmake(m, undo);
            if self.aborted {
                return 0;
            }
            if score > best {
                best = score;
                if score > alpha {
                    alpha = score;
                    best_move = Some(m);
                    self.record_line(m, ply);
                    if score >= beta {
                        break;
                    }
                }
            }
        }
        if !self.limits.full_width {
            let entry = Entry {
                best: best_move,
                score: best,
                depth: 0,
                bound: if best >= beta {
                    Bound::Lower
                } else {
                    Bound::Upper
                },
            };
            self.table.put(hash, ply, entry);
        }
        best
    }
}
