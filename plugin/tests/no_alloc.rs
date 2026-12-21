// srdrums - DIY 1978 Drums
// Copyright (c) 2026 Simone Pandolfi
//
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The audio path does not allocate (02, step 7): engine, sequencer and
//! gates, sample by sample as in `process()`, with rhythm changes, a loop of
//! the DAW's position and parameter changes, inside the allocation guard that
//! nice-plug's `assert_process_allocs` installs (`nice-assert-no-alloc`, with
//! `warn_debug`: violations are counted). The validators never run the
//! sequencer (their transport does not play), hence this test.
//!
//! In this crate because the guard is the global allocator of nice-plug with
//! `assert_process_allocs`: a test of `srdrums-core` with an allocator of
//! its own would conflict with it in `cargo test --workspace`.
//!
//! Debug builds only: in release `nice-assert-no-alloc` has its default
//! feature `disable_release` (which excludes `warn_release`), the guard does
//! nothing and the violation counters do not exist.

#![cfg(debug_assertions)]

use nice_assert_no_alloc::{assert_no_alloc, reset_violation_count, violation_count};
use srdrums_core::engine::{Engine, Levels, TrimmerPositions};
use srdrums_core::rhythms::Library;
use srdrums_core::sequencer::{BlockInput, Sequencer};
use srdrums_core::triggers::GateGenerator;

#[test]
fn the_audio_path_does_not_allocate() {
    let fs = 48_000.0;
    let block = 480;
    let lib = Library::built_in().unwrap();
    let mut engine = Engine::new(fs);
    let mut gates = GateGenerator::new(fs);
    let mut seq = Sequencer::new();
    let mut trims = TrimmerPositions::default();
    let per_sample = 120.0 / 60.0 / fs;
    let blocks = (10.0 * fs) as usize / block;

    reset_violation_count();
    let sink = assert_no_alloc(|| {
        let mut sink = 0.0f32;
        for b in 0..blocks {
            let i = b * block;
            // Every second a new rhythm (all groups in turn), a trimmer
            // moves, and the DAW's position loops every 4 s.
            let second = i / fs as usize;
            let g = second % lib.groups.len();
            let r = second % lib.groups[g].rhythms.len();
            trims.vr4[0] = 0.25 + 0.01 * (second % 10) as f32;
            engine.set_trimmers(&trims);
            // The tempo changes every second: the gates follow it.
            let tempo = 100.0 + 10.0 * (second % 5) as f64;
            gates.set_tempo(tempo);
            seq.begin_block(&BlockInput {
                run: true,
                group: g,
                rhythm: r,
                pos_beats: Some((i % (4 * fs as usize)) as f64 * per_sample),
                tempo,
                fs,
            });
            let levels = Levels {
                master: 0.5 + 0.05 * (second % 10) as f32,
                ..Levels::UNITY
            };
            for _ in 0..block {
                seq.tick(&lib, &mut gates);
                let gt = gates.tick();
                sink += engine.tick(&gt, &levels);
            }
        }
        sink
    });
    let n = violation_count();
    assert!(sink.is_finite());
    assert_eq!(n, 0, "{n} allocations on the audio path");
}
