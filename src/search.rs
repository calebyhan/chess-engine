//! Iterative-deepening alpha-beta search with quiescence.
//!
//! Deliberately plain. The main search tries only the previous iteration's best
//! line first. Quiescence also orders captures, because without that it does not
//! finish in open positions. Everything else waits for Phase 4, where each
//! addition is tested on its own.

use crate::eval::evaluate;
use crate::game::Game;
use crate::time::Budget;
use crate::types::{Move, PieceType};
use std::cmp::Reverse;
use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub const MAX_PLY: usize = 128;
pub const MAX_DEPTH: u32 = 100;
const INFINITY: i32 = 32_000;
/// Being mated in n plies scores -(MATE - n).
pub const MATE: i32 = 30_000;
const MATE_BOUND: i32 = MATE - MAX_PLY as i32;

#[derive(Clone, Copy, Default, Debug)]
pub struct Limits {
    pub depth: Option<u32>,
    pub nodes: Option<u64>,
    pub budget: Budget,
}

/// The state after an iteration, or when the search was cut short.
pub struct Report<'a> {
    pub depth: u32,
    pub selective_depth: usize,
    pub score: i32,
    pub nodes: u64,
    pub elapsed: Duration,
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
            " nodes {} nps {:.0} time {} pv",
            self.nodes,
            nps,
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

/// Searches until a limit is reached or `stop` is set. Time counts from `start`.
pub fn search(
    game: Game,
    limits: Limits,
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
        game,
        limits,
        start,
        stop,
        aborted: false,
        nodes: 0,
        selective_depth: 0,
        lines: vec![Vec::new(); MAX_PLY + 2],
        root_score: 0,
        previous: Vec::new(),
        on_previous: false,
    };
    for depth in 1..=limits.depth.unwrap_or(MAX_DEPTH).clamp(1, MAX_DEPTH) {
        s.lines[0].clear();
        s.selective_depth = 0;
        s.on_previous = true;
        let score = s.negamax(-INFINITY, INFINITY, depth, 0);
        let elapsed = start.elapsed();
        let mut send = |depth, score, pv| {
            report(&Report {
                depth,
                selective_depth: s.selective_depth,
                score,
                nodes: s.nodes,
                elapsed,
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
        result.best = s.lines[0].first().copied();
        result.score = score;
        result.depth = depth;
        s.previous.clone_from(&s.lines[0]);
        if limits.budget.soft.is_some_and(|soft| elapsed >= soft) {
            break;
        }
    }
    result.nodes = s.nodes;
    result
}

struct Searcher<'a> {
    game: Game,
    limits: Limits,
    start: Instant,
    stop: &'a AtomicBool,
    aborted: bool,
    nodes: u64,
    selective_depth: usize,
    /// Best line found from each ply onwards.
    lines: Vec<Vec<Move>>,
    /// Score of `lines[0]`, which an unfinished iteration may have changed.
    root_score: i32,
    /// Best line of the last finished iteration.
    previous: Vec<Move>,
    /// Whether the current node lies on `previous`.
    on_previous: bool,
}

impl Searcher<'_> {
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

    /// Rank of a move in quiescence: most valuable victim first, then least
    /// valuable attacker. A promotion counts as winning the new piece.
    fn capture_rank(&self, m: Move) -> usize {
        let pos = self.game.position();
        let value = |piece: Option<PieceType>| piece.map_or(0, |p| p.index() + 1);
        // En passant lands on an empty square, but the victim is a pawn.
        let victim = value(pos.piece_on(m.to())).max(usize::from(m.is_capture()));
        (victim + value(m.promotion())) * 8 - value(pos.piece_on(m.from()))
    }

    /// Best score for the side to move. Meaningless once `aborted` is set.
    fn negamax(&mut self, mut alpha: i32, beta: i32, depth: u32, ply: usize) -> i32 {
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
        let mut moves = self.game.position().legal_moves();
        if moves.is_empty() {
            return self.no_moves_score(ply);
        }
        // Checked after mate, which takes priority over the fifty-move rule.
        if ply > 0 && self.game.position().halfmove_clock() >= 100 {
            return 0;
        }

        if self.on_previous {
            let expected = self.previous.get(ply);
            match moves.iter().position(|m| Some(m) == expected) {
                Some(i) => moves[..=i].rotate_right(1),
                None => self.on_previous = false,
            }
        }

        let mut best = -INFINITY;
        for &m in moves.iter() {
            let undo = self.game.make(m);
            let score = -self.negamax(-beta, -alpha, depth - 1, ply + 1);
            self.game.unmake(m, undo);
            // Only the first path down follows the previous line.
            self.on_previous = false;
            if self.aborted {
                return 0;
            }
            if score > best {
                best = score;
                if score > alpha {
                    alpha = score;
                    self.record_line(m, ply);
                    if ply == 0 {
                        self.root_score = score;
                    }
                    if score >= beta {
                        break;
                    }
                }
            }
        }
        best
    }

    /// Plays out captures and promotions, and every reply to a check, so that
    /// only quiet positions are evaluated.
    fn quiesce(&mut self, mut alpha: i32, beta: i32, ply: usize) -> i32 {
        self.lines[ply].clear();
        if self.enter(ply) {
            return 0;
        }
        let pos = self.game.position();
        if pos.has_insufficient_material() {
            return 0;
        }
        let mut moves = pos.legal_moves();
        if moves.is_empty() {
            return self.no_moves_score(ply);
        }
        if pos.halfmove_clock() >= 100 {
            return 0;
        }
        if ply >= MAX_PLY {
            return evaluate(pos);
        }

        let in_check = !pos.checkers().is_empty();
        let mut best = -INFINITY;
        if !in_check {
            // The side to move can usually do at least as well by not capturing.
            best = evaluate(pos);
            if best >= beta {
                return best;
            }
            alpha = alpha.max(best);
        }
        // Forcing moves go to the front. The rest are needed only in check.
        let mut forcing = 0;
        for i in 0..moves.len() {
            if moves[i].is_capture() || moves[i].promotion().is_some() {
                moves.swap(forcing, i);
                forcing += 1;
            }
        }
        moves[..forcing].sort_unstable_by_key(|&m| Reverse(self.capture_rank(m)));
        let count = if in_check { moves.len() } else { forcing };
        for &m in &moves[..count] {
            let undo = self.game.make(m);
            let score = -self.quiesce(-beta, -alpha, ply + 1);
            self.game.unmake(m, undo);
            if self.aborted {
                return 0;
            }
            if score > best {
                best = score;
                if score > alpha {
                    alpha = score;
                    self.record_line(m, ply);
                    if score >= beta {
                        break;
                    }
                }
            }
        }
        best
    }
}
