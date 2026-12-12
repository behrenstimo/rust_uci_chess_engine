//! Trains the network of the engine's NNUE evaluation (src/nnue.rs):
//! (768 -> HIDDEN_SIZE)x2 -> 1 with SCReLU and OUTPUT_BUCKETS output buckets (by the
//! number of pieces), on positions converted by tools/to_bullet.
//!
//! Usage: cargo run --release --features cuda -- NET_ID DATA_FILE... [--superbatches N] [--wdl W]
//! A superbatch is about 100M positions (default 40); W is the weight of the game result
//! in the training target, the rest being the search score (default 0.5).
//! Checkpoints go to trainer/checkpoints/NET_ID-N/; the engine uses quantised.bin from
//! there, copied to nets/nnue.bin.

use bullet::{
    game::{inputs::Chess768, outputs::MaterialCount},
    nn::optimiser::AdamW,
    trainer::{
        save::SavedFormat,
        schedule::{TrainingSchedule, TrainingSteps, lr, wdl},
        settings::LocalSettings,
    },
    value::{ValueTrainerBuilder, loader},
};

/// Must match HIDDEN in src/nnue.rs.
const HIDDEN_SIZE: usize = 256;
/// Must match OUTPUT_BUCKETS in src/nnue.rs.
const OUTPUT_BUCKETS: usize = 8;
/// Centipawns per unit of the network output (SCALE in src/nnue.rs).
const SCALE: i32 = 400;
/// Quantisation of the saved network (QA and QB in src/nnue.rs).
const QA: i16 = 255;
const QB: i16 = 64;

fn main() {
    let mut superbatches = 40;
    // 0.15 tested best on 2026-12-11 (0.0, 0.3, 0.5 and 0.75 were weaker).
    let mut wdl = 0.15;
    let mut net_id = None;
    let mut data_files = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--superbatches" => superbatches = args.next().and_then(|v| v.parse().ok()).expect("--superbatches N"),
            "--wdl" => wdl = args.next().and_then(|v| v.parse().ok()).expect("--wdl W"),
            _ if net_id.is_none() => net_id = Some(arg),
            _ => data_files.push(arg),
        }
    }
    let Some(net_id) = net_id.filter(|_| !data_files.is_empty()) else {
        eprintln!("usage: trainer NET_ID DATA_FILE... [--superbatches N] [--wdl W]");
        std::process::exit(1);
    };
    let data_files: Vec<&str> = data_files.iter().map(String::as_str).collect();

    let mut trainer = ValueTrainerBuilder::default()
        .dual_perspective()
        // Clips the weights to [-1.98, 1.98], which the inference relies on.
        .optimiser(AdamW)
        .inputs(Chess768)
        .output_buckets(MaterialCount::<OUTPUT_BUCKETS>)
        // The layout of the Network struct in src/nnue.rs.
        .save_format(&[
            SavedFormat::id("l0w").round().quantise::<i16>(QA),
            SavedFormat::id("l0b").round().quantise::<i16>(QA),
            // One row of 2 * HIDDEN_SIZE weights per output bucket.
            SavedFormat::id("l1w").round().quantise::<i16>(QB).transpose(),
            SavedFormat::id("l1b").round().quantise::<i16>(QA * QB),
        ])
        // target = wdl * result + (1 - wdl) * sigmoid(score / SCALE)
        .loss_fn(|output, target| output.sigmoid().squared_error(target))
        .build(|builder, stm_inputs, ntm_inputs, output_buckets| {
            let l0 = builder.new_affine("l0", 768, HIDDEN_SIZE);
            let l1 = builder.new_affine("l1", 2 * HIDDEN_SIZE, OUTPUT_BUCKETS);

            let stm_hidden = l0.forward(stm_inputs).screlu();
            let ntm_hidden = l0.forward(ntm_inputs).screlu();
            l1.forward(stm_hidden.concat(ntm_hidden)).select(output_buckets)
        });

    let schedule = TrainingSchedule {
        net_id,
        eval_scale: SCALE as f32,
        steps: TrainingSteps {
            batch_size: 16_384,
            // About 100M positions per superbatch.
            batches_per_superbatch: 6104,
            start_superbatch: 1,
            end_superbatch: superbatches,
        },
        wdl_scheduler: wdl::ConstantWDL { value: wdl },
        lr_scheduler: lr::CosineDecayLR { initial_lr: 0.001, final_lr: 0.001 * 0.3f32.powi(5), final_superbatch: superbatches },
        // The last superbatch is always saved as well.
        save_rate: 10,
    };

    let settings = LocalSettings { threads: 4, test_set: None, output_directory: "checkpoints", batch_queue_size: 64 };
    let data_loader = loader::DirectSequentialDataLoader::new(&data_files);

    trainer.run(&schedule, &settings, &data_loader);

    // Reference values for checking the engine's inference (it should agree within a few cp).
    for fen in [
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNB1KBNR w KQkq - 0 1",
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
        "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 b - - 0 1",
    ] {
        println!("eval {:6.0} cp  {fen}", SCALE as f32 * trainer.eval(fen));
    }
}
