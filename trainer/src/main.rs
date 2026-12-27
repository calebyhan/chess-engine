//! Trains the engine's evaluation network on self-play positions.
//!
//! Usage: trainer <name> <hidden> <superbatches> <shuffled data file>
//!
//! Checkpoints go to `data/networks`. The layout must match `src/network.rs`.

mod inputs;

use bullet_compiler::tensor::TValue;
use bullet_lib::{
    game::{inputs::SparseInputType, outputs::MaterialCount},
    nn::{
        Affine, InitSettings,
        optimiser::{AdamW, AdamWParams},
    },
    trainer::{
        save::SavedFormat,
        schedule::{TrainingSchedule, TrainingSteps, lr, wdl},
        settings::LocalSettings,
    },
    value::{ValueTrainerBuilder, loader::DirectSequentialDataLoader},
};
use inputs::{Inputs, PAIRS_FROM, PIECES};

/// Sets of weights after the hidden layer, chosen by the number of pieces left.
const OUTPUTS: usize = 8;
const SCALE: f32 = 400.0;
const HIDDEN_ONE: i16 = 255;
const SECOND_ONE: i16 = 64;
/// Values in the two small layers.
const SECOND: usize = 16;
const THIRD: usize = 32;

/// Weights by input, set and output, put in the order set, input and output.
fn by_set(weights: &[f32], outputs: usize) -> Vec<f32> {
    let inputs = weights.len() / (OUTPUTS * outputs);
    let mut to = Vec::with_capacity(weights.len());
    for set in 0..OUTPUTS {
        for input in 0..inputs {
            let start = (input * OUTPUTS + set) * outputs;
            to.extend_from_slice(&weights[start..start + outputs]);
        }
    }
    to
}

/// The weights of pairs, limited to 8 bits and as the engine keeps them: of every 32,
/// number i of the first 16 with its highest bit flipped, then number i of the last 16.
fn packed(weights: &[f32]) -> Vec<f32> {
    let one = f32::from(HIDDEN_ONE);
    let whole = |w: f32| (w * one).round().clamp(-127.0, 127.0);
    let mut to = Vec::with_capacity(weights.len());
    for group in weights.as_chunks::<32>().0 {
        for i in 0..16 {
            let (lower, upper) = (whole(group[i]), whole(group[16 + i]));
            let flipped = if lower < 0.0 {
                lower + 128.0
            } else {
                lower - 128.0
            };
            to.extend([flipped / one, upper / one]);
        }
    }
    to
}

/// Random weights for the pieces by king area, large enough for about 32 of them at a
/// time. Zero for what the areas have in common and for the pairs, so that pairs seldom
/// seen do not stay random.
fn starting_weights(hidden: usize) -> Vec<f32> {
    let mut state = 1u64;
    let mut random = || {
        state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    };
    let mut weights = vec![0.0; Inputs.num_inputs() * hidden];
    for w in &mut weights[PIECES * hidden..PAIRS_FROM * hidden] {
        // Normally distributed, with a variance of 2 / 32.
        let size = (-2.0 * (1.0 - random()).ln()).sqrt();
        *w = (0.25 * size * (std::f64::consts::TAU * random()).cos()) as f32;
    }
    weights
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [name, hidden, superbatches, data] = &args[..] else {
        panic!("Usage: trainer <name> <hidden> <superbatches> <shuffled data file>");
    };
    let hidden: usize = hidden.parse().expect("a hidden layer size");
    let superbatches: usize = superbatches.parse().expect("a number of superbatches");

    let mut trainer = ValueTrainerBuilder::default()
        .dual_perspective()
        // Its default limits keep weights within 1.98, so that those of the second
        // layer fit 8 bits.
        .optimiser(AdamW)
        .inputs(Inputs)
        .output_buckets(MaterialCount::<OUTPUTS>)
        .save_format(&[
            // There are so many pairs that their weights are kept in 8 bits.
            SavedFormat::id("l0w")
                .transform(move |_, w| {
                    let limit = 127.0 / f32::from(HIDDEN_ONE);
                    let pairs = &w[PAIRS_FROM * hidden..];
                    let beyond = pairs.iter().filter(|w| w.abs() > limit).count();
                    println!("{beyond} of {} pair weights clipped", pairs.len());
                    packed(pairs)
                })
                .round()
                .quantise::<i8>(HIDDEN_ONE),
            // What all areas have in common is added to each.
            SavedFormat::id("l0w")
                .transform(move |_, w| {
                    let (common, areas) = w[..PAIRS_FROM * hidden].split_at(PIECES * hidden);
                    let common = common.iter().cycle();
                    areas.iter().zip(common).map(|(a, b)| a + b).collect()
                })
                .round()
                .quantise::<i16>(HIDDEN_ONE),
            SavedFormat::id("l0b").round().quantise::<i16>(HIDDEN_ONE),
            // By set, four inputs, output and input, as the engine multiplies them.
            SavedFormat::id("l1w")
                .transform(move |_, w| {
                    let from = |set: usize, four: usize, output: usize, i: usize| {
                        w[(four * 4 + i) * OUTPUTS * SECOND + set * SECOND + output]
                    };
                    let mut to = Vec::with_capacity(w.len());
                    for set in 0..OUTPUTS {
                        for four in 0..hidden / 4 {
                            for output in 0..SECOND {
                                to.extend((0..4).map(|i| from(set, four, output, i)));
                            }
                        }
                    }
                    to
                })
                .round()
                .quantise::<i8>(SECOND_ONE),
            SavedFormat::id("l1b"),
            // By set, input and output.
            SavedFormat::id("l2w").transform(|_, w| by_set(&w, THIRD)),
            SavedFormat::id("l2b"),
            SavedFormat::id("l3w").transform(|_, w| by_set(&w, 1)),
            SavedFormat::id("l3b"),
        ])
        .loss_fn(|output, target| output.sigmoid().squared_error(target))
        .build(|builder, own_inputs, other_inputs, outputs| {
            let start = InitSettings::Custom(TValue::F32(starting_weights(hidden)));
            let layer = Affine {
                weights: builder.new_weights("l0w", (hidden, Inputs.num_inputs()), start),
                bias: builder.new_weights("l0b", (hidden, 1), InitSettings::Zeroed),
            };
            let second = builder.new_affine("l1", hidden, OUTPUTS * SECOND);
            let third = builder.new_affine("l2", SECOND, OUTPUTS * THIRD);
            let output = builder.new_affine("l3", THIRD, OUTPUTS);
            // Each half of the hidden layer is multiplied by the other.
            let half = |inputs, start| {
                let part = layer.slice(start, start + hidden / 2);
                part.forward(inputs).crelu()
            };
            let own = half(own_inputs, 0) * half(own_inputs, hidden / 2);
            let other = half(other_inputs, 0) * half(other_inputs, hidden / 2);
            let x = second.forward(own.concat(other)).select(outputs).screlu();
            let x = third.forward(x).select(outputs).screlu();
            output.forward(x).select(outputs)
        });
    // Two piece weights are added up, so each may be only half as large.
    let limits = AdamWParams {
        max_weight: 0.99,
        min_weight: -0.99,
        ..Default::default()
    };
    trainer.optimiser.set_params_for_weight("l0w", limits);

    let schedule = TrainingSchedule {
        net_id: name.clone(),
        eval_scale: SCALE,
        steps: TrainingSteps {
            // About 100 million positions per superbatch.
            batch_size: 16_384,
            batches_per_superbatch: 6_104,
            start_superbatch: 1,
            end_superbatch: superbatches,
        },
        // How far the target leans towards the game's result, away from the
        // search score.
        // 0 for positions that the teacher scored: its scores hold the result.
        wdl_scheduler: wdl::ConstantWDL {
            value: std::env::var("RESULT_SHARE").map_or(0.3, |s| s.parse().unwrap()),
        },
        lr_scheduler: lr::CosineDecayLR {
            initial_lr: 0.001,
            final_lr: 0.000_01,
            final_superbatch: superbatches,
        },
        save_rate: 10,
    };
    let settings = LocalSettings {
        threads: 7,
        test_set: None,
        output_directory: "data/networks",
        batch_queue_size: 64,
    };
    trainer.run(
        &schedule,
        &settings,
        &DirectSequentialDataLoader::new(&[data]),
    );
}
