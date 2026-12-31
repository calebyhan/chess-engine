//! Deciding how long to think.

use crate::types::Color;
use std::time::Duration;

/// Moves the game is assumed to have left when there is no `movestogo`.
const EXPECTED_MOVES: u32 = 23;

/// What the `go` command said about time.
#[derive(Clone, Copy, Default, Debug)]
pub struct Clock {
    /// Remaining time by colour.
    pub time: [Option<Duration>; 2],
    pub increment: [Duration; 2],
    pub moves_to_go: Option<u32>,
    pub move_time: Option<Duration>,
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Budget {
    /// Do not start another iteration after this long.
    pub soft: Option<Duration>,
    /// Abandon the search after this long.
    pub hard: Option<Duration>,
}

impl Clock {
    /// `overhead` is set aside for delays outside the search.
    pub fn budget(&self, side: Color, overhead: Duration) -> Budget {
        const MINIMUM: Duration = Duration::from_millis(1);
        if let Some(t) = self.move_time {
            let hard = t.saturating_sub(overhead).max(MINIMUM);
            return Budget {
                soft: None,
                hard: Some(hard),
            };
        }
        let Some(time) = self.time[side.index()] else {
            return Budget::default();
        };
        let available = time.saturating_sub(overhead);
        let moves = self.moves_to_go.unwrap_or(EXPECTED_MOVES);
        let share =
            available / moves.clamp(1, EXPECTED_MOVES) + self.increment[side.index()].mul_f64(0.75);
        // Never stake more than a fifth of what is left on one move.
        let hard = share.mul_f64(4.0).min(available / 5).max(MINIMUM);
        Budget {
            soft: Some(share.mul_f64(0.6).min(hard)),
            hard: Some(hard),
        }
    }
}
