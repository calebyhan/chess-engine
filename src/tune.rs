//! The numbers that steer the search, found by self-play.
//!
//! They are constants, unless the program is built with the feature `tune`. Then
//! every thread has its own values, so that different ones can play each other.

/// A number, with the range in which to look for a better value.
pub struct Parameter {
    pub name: &'static str,
    pub value: i32,
    pub low: i32,
    pub high: i32,
}

macro_rules! parameters {
    ($($(#[$note:meta])* $name:ident = $value:literal in $low:literal..$high:literal;)*) => {
        #[allow(non_camel_case_types)]
        #[cfg(feature = "tune")]
        enum Index { $($name),* }

        pub const PARAMETERS: [Parameter; [$($value),*].len()] = [$(
            Parameter { name: stringify!($name), value: $value, low: $low, high: $high }
        ),*];

        $(
            $(#[$note])*
            #[inline(always)]
            pub fn $name() -> i32 {
                #[cfg(feature = "tune")]
                return VALUES.with(|v| v[Index::$name as usize].get());
                #[cfg(not(feature = "tune"))]
                $value
            }
        )*
    };
}

#[cfg(feature = "tune")]
thread_local! {
    static VALUES: [std::cell::Cell<i32>; PARAMETERS.len()] =
        const { [const { std::cell::Cell::new(0) }; PARAMETERS.len()] };
}

/// Changes the numbers for searches on this thread. Before the first call they
/// are all zero.
#[cfg(feature = "tune")]
pub fn set(values: &[i32]) {
    assert_eq!(values.len(), PARAMETERS.len());
    VALUES.with(|v| v.iter().zip(values).for_each(|(v, &new)| v.set(new)));
}

parameters! {
    /// Give up on the opponent's behalf when this far ahead, for each ply left.
    far_ahead = 94 in 20..180;
    /// How much of what the guess is above the bound to return then, in 1024ths.
    ahead_trust = 717 in 0..1024;
    /// Look at captures only when this far behind: always, and for each squared ply.
    far_behind_base = 365 in 0..500;
    far_behind_growth = 331 in 30..400;
    /// Plies to take off after passing, in 1024ths: always, for each ply of depth
    /// and for each centipawn ahead.
    null_move_base = 4017 in 2048..6144;
    null_move_depth = 322 in 64..512;
    null_move_ahead = 5 in 0..10;
    /// Skip quiet moves when this far behind, plus some for each ply left.
    hopeless_base = 63 in 0..300;
    hopeless_depth = 52 in 5..250;
    /// Skip quiet moves with a history this bad for each ply left.
    hopeless_history = 2445 in 400..5000;
    /// Skip quiet moves after this many moves, in sixteenths: always, and for each
    /// squared ply.
    late_base = 115 in 16..256;
    late_growth = 61 in 8..96;
    /// Change the margin or the reduction when the evaluation has risen or not.
    ahead_improving = 29 in 0..160;
    ahead_slipped = 52 in 0..100;
    reduce_falling = 1091 in 0..1400;
    /// Skip moves that lose this much, times the depth or its square.
    losing_capture = 95 in 30..250;
    losing_quiet = 27 in 2..80;
    /// Plies to take off late moves, in 1024ths.
    reduce_base = 512 in 0..2048;
    reduce_growth = 415 in 200..900;
    reduce_wide = 662 in 0..2048;
    reduce_refute = 1601 in 0..2500;
    reduce_history = 172 in 20..350;
    reduce_unsure = 16 in 0..60;
    reduce_capture_first = 807 in 0..2048;
    /// How much of the plies to take off is learned from examples, in 1024ths, 0 for
    /// none. Then what that is at usual odds, in 1024ths of a ply, and how much less for
    /// odds e times as high.
    learned_share = 512 in 0..1024;
    learned_base = 4681 in 2048..7168;
    learned_slope = 600 in 0..1500;
    /// Look a ply deeper after a reduced move that beat the best by more than the
    /// first, and a ply less deeply if by less than the second.
    deeper_after = 80 in 10..150;
    shallower_below = 26 in 0..40;
    /// Look a ply less deeply after a reduction if both evaluations add up to this.
    hindsight_less = 134 in 40..350;
    /// Try captures against a bound this much higher.
    high_capture = 323 in 80..400;
    /// Skip captures that win nothing when further behind than this.
    capture_hope = 310 in 50..500;
    /// How much worse all others must be to look deeper after a move, in 64ths
    /// for each ply left, and how much more to look deeper still.
    singular_margin = 120 in 16..192;
    singular_twice = 13 in 2..100;
    /// A move that beats the bound by this much counts as found a ply deeper.
    clear_win = 27 in 10..200;
    /// History for each squared ply, up to a limit.
    reward = 112 in 4..128;
    reward_limit = 4519 in 500..6000;
    penalty = 94 in 4..128;
    penalty_limit = 1402 in 500..6000;
    /// Half the first window around the last score.
    window = 33 in 6..80;
    /// The share of a reward for a quiet move that leaves no good answer, in 1024ths.
    reward_unanswered = 300 in 0..1024;
    /// History for each centipawn that a quiet move changes the evaluation, in
    /// sixteenths, up to a limit.
    credit_gain = 8 in 0..128;
    credit_limit = 150 in 0..1500;
    /// How much each history counts, in 128ths: by squares, as an answer to the last
    /// move, after the own last move, after the one before that, and with these pawns.
    history_plain = 128 in 32..256;
    history_answer = 128 in 32..256;
    history_follow = 128 in 32..256;
    history_earlier = 32 in 0..192;
    history_pawns = 48 in 0..192;
    /// The same for captures, in 1024ths. At 64 it can outweigh one kind of victim.
    capture_learned = 64 in 0..512;
    /// How far to trust corrections of the evaluation, in 128ths, by what they go by,
    /// and how fast to learn them, in 1024ths.
    correct_pawns = 104 in 20..200;
    correct_pieces = 104 in 20..200;
    correct_line = 104 in 20..200;
    correction_rate = 62 in 30..350;
}
