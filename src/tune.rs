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
    far_ahead = 80 in 20..180;
    /// Plies to take off after passing, in 1024ths: always, for each ply of depth
    /// and for each centipawn ahead.
    null_move_base = 4096 in 2048..6144;
    null_move_depth = 256 in 64..512;
    null_move_ahead = 0 in 0..10;
    /// Skip quiet moves when this far behind, plus some for each ply left.
    hopeless_base = 100 in 0..300;
    hopeless_depth = 100 in 30..250;
    /// Skip quiet moves with a history this bad for each ply left.
    hopeless_history = 1500 in 400..5000;
    /// Skip quiet moves after this many moves, in sixteenths: always, and for each
    /// squared ply.
    late_base = 96 in 16..256;
    late_growth = 32 in 8..96;
    /// Change the margin or the reduction when the evaluation has risen or not.
    ahead_improving = 40 in 0..160;
    reduce_falling = 200 in 0..1400;
    /// Skip moves that lose this much, times the depth or its square.
    losing_capture = 100 in 30..250;
    losing_quiet = 30 in 8..80;
    /// Plies to take off late moves, in 1024ths.
    reduce_base = 768 in 0..2048;
    reduce_growth = 455 in 200..900;
    reduce_wide = 1024 in 0..2048;
    reduce_refute = 1024 in 0..2500;
    reduce_history = 128 in 20..350;
    /// History for each squared ply, up to a limit.
    reward = 16 in 4..64;
    reward_limit = 2000 in 500..6000;
    penalty = 16 in 4..64;
    penalty_limit = 2000 in 500..6000;
    /// Half the first window around the last score.
    window = 20 in 6..50;
    /// How far to trust corrections of the evaluation, in 128ths, and how fast
    /// to learn them, in 1024ths.
    correction_weight = 64 in 20..160;
    correction_rate = 128 in 30..350;
}
