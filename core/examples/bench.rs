// srdrums - DIY 1978 Drums
// Copyright (c) 2026 Simone Pandolfi
//
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Cost of the audio path of the plugin without a host (02, step 7): engine,
//! sequencer and gates, sample by sample, as in `process()`.
//!
//!     cargo run --release -p srdrums-core --example bench
//!
//! For each sample rate and block size it plays the busiest built-in rhythm
//! (the most hits per step) for 20 s, three times, and reports (best run):
//! the mean cost per sample; the first block (cold caches, voices starting);
//! after one second of warm-up, the 99.9th percentile and the worst of the
//! block times. Block times are shares of the block's duration. A worst block
//! far above the percentile is a stall (the operating system suspending the
//! thread), not the cost of the computation.

use std::time::Instant;

use srdrums_core::engine::{Engine, Levels, TrimmerPositions};
use srdrums_core::rhythms::Library;
use srdrums_core::sequencer::{BlockInput, Sequencer};
use srdrums_core::triggers::GateGenerator;

const SECONDS: f64 = 20.0;
const RUNS: usize = 3;
const TEMPO: f64 = 120.0;

/// Times of one run (seconds).
struct Stats {
    /// Mean per sample, whole run.
    mean: f64,
    /// First block.
    first: f64,
    /// 99.9th percentile and worst block, after one second.
    p999: f64,
    worst: f64,
    /// Index of the worst block.
    worst_at: usize,
}

fn main() {
    let lib = Library::built_in().expect("built-in rhythms");
    // Busiest rhythm: most hits per step.
    let (g, r, density) = lib
        .groups
        .iter()
        .enumerate()
        .flat_map(|(g, group)| {
            group.rhythms.iter().enumerate().map(move |(r, rhythm)| {
                let hits: usize = rhythm
                    .steps
                    .iter()
                    .map(|s| s.iter().filter(|&&x| x).count())
                    .sum();
                (g, r, hits as f64 / rhythm.steps.len() as f64)
            })
        })
        .max_by(|a, b| a.2.total_cmp(&b.2))
        .expect("at least one rhythm");
    println!(
        "rhythm: {} / {} ({density:.2} hits per step), {TEMPO} BPM, {SECONDS} s, best of {RUNS} runs",
        lib.groups[g].name, lib.groups[g].rhythms[r].name
    );
    println!(
        "{:>7} {:>6} {:>10} {:>12} {:>12} {:>12} {:>9}",
        "fs", "block", "us/sample", "first block", "p99.9 block", "worst block", "worst at"
    );
    for fs in [44_100.0, 48_000.0, 96_000.0] {
        for block in [128usize, 480, 512, 1024] {
            let s = (0..RUNS)
                .map(|_| run(&lib, g, r, fs, block))
                .min_by(|a, b| a.p999.total_cmp(&b.p999))
                .expect("runs");
            let pct = |t: f64| t / (block as f64 / fs) * 100.0;
            println!(
                "{fs:>7} {block:>6} {:>10.3} {:>11.1}% {:>11.1}% {:>11.1}% {:>9}",
                s.mean * 1e6,
                pct(s.first),
                pct(s.p999),
                pct(s.worst),
                s.worst_at
            );
        }
    }
}

fn run(lib: &Library, g: usize, r: usize, fs: f64, block: usize) -> Stats {
    let mut engine = Engine::new(fs);
    engine.set_trimmers(&TrimmerPositions::default());
    let mut gates = GateGenerator::new(fs);
    gates.set_tempo(TEMPO);
    let mut seq = Sequencer::new();
    let blocks = (SECONDS * fs) as usize / block;
    let warm_up = (fs as usize).div_ceil(block);
    let mut times = Vec::with_capacity(blocks);
    let mut sink = 0.0f32;
    let start = Instant::now();
    for _ in 0..blocks {
        let t = Instant::now();
        seq.begin_block(&BlockInput {
            run: true,
            group: g,
            rhythm: r,
            pos_beats: None,
            tempo: TEMPO,
            fs,
        });
        for _ in 0..block {
            seq.tick(lib, &mut gates);
            let gt = gates.tick();
            sink += engine.tick(&gt, &Levels::UNITY);
        }
        times.push(t.elapsed().as_secs_f64());
    }
    let total = start.elapsed().as_secs_f64();
    std::hint::black_box(sink);
    let (worst_at, worst) = times
        .iter()
        .copied()
        .enumerate()
        .skip(warm_up)
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .expect("blocks after the warm-up");
    let mut after = times[warm_up..].to_vec();
    after.sort_by(f64::total_cmp);
    let p999 = after[((after.len() as f64 * 0.999) as usize).min(after.len() - 1)];
    Stats {
        mean: total / (blocks * block) as f64,
        first: times[0],
        p999,
        worst,
        worst_at,
    }
}
