//! Trains the engine's evaluation network on self-play positions.
//!
//! Usage: trainer <name> <hidden> <superbatches> <shuffled data file>
//!
//! Checkpoints go to `data/networks`. The layout must match `src/network.rs`.

use bullet_lib::{
    game::{inputs::Chess768, outputs::MaterialCount},
    nn::optimiser::AdamW,
    trainer::{
        save::SavedFormat,
        schedule::{TrainingSchedule, TrainingSteps, lr, wdl},
        settings::LocalSettings,
    },
    value::{ValueTrainerBuilder, loader::DirectSequentialDataLoader},
};

/// Sets of output weights, chosen by the number of pieces left.
const OUTPUTS: usize = 8;
const SCALE: f32 = 400.0;
const HIDDEN_ONE: i16 = 255;
const OUTPUT_ONE: i16 = 64;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [name, hidden, superbatches, data] = &args[..] else {
        panic!("Usage: trainer <name> <hidden> <superbatches> <shuffled data file>");
    };
    let hidden: usize = hidden.parse().expect("a hidden layer size");
    let superbatches: usize = superbatches.parse().expect("a number of superbatches");

    let mut trainer = ValueTrainerBuilder::default()
        .dual_perspective()
        // Its default limits keep weights within 1.98, so that an output weight
        // times an activation fits 16 bits in the engine.
        .optimiser(AdamW)
        .inputs(Chess768)
        .output_buckets(MaterialCount::<OUTPUTS>)
        .save_format(&[
            SavedFormat::id("l0w").round().quantise::<i16>(HIDDEN_ONE),
            SavedFormat::id("l0b").round().quantise::<i16>(HIDDEN_ONE),
            // Transposed, so that each set is stored in one piece.
            SavedFormat::id("l1w")
                .round()
                .quantise::<i16>(OUTPUT_ONE)
                .transpose(),
            SavedFormat::id("l1b")
                .round()
                .quantise::<i16>(HIDDEN_ONE * OUTPUT_ONE),
        ])
        .loss_fn(|output, target| output.sigmoid().squared_error(target))
        .build(|builder, own_inputs, other_inputs, outputs| {
            let layer = builder.new_affine("l0", 768, hidden);
            let output = builder.new_affine("l1", 2 * hidden, OUTPUTS);
            let own = layer.forward(own_inputs).screlu();
            let other = layer.forward(other_inputs).screlu();
            output.forward(own.concat(other)).select(outputs)
        });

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
        wdl_scheduler: wdl::ConstantWDL { value: 0.3 },
        lr_scheduler: lr::CosineDecayLR {
            initial_lr: 0.001,
            final_lr: 0.000_01,
            final_superbatch: superbatches,
        },
        save_rate: 10,
    };
    let settings = LocalSettings {
        threads: 4,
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
