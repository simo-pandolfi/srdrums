// srdrums - DIY 1978 Drums
// Copyright (c) 2026 Simone Pandolfi
//
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Sequencer without a host (02/D16-A, 02/D19-A, 02/D20-A).

use sr1978drums::machine::Trigger;
use srdrums_core::rhythms::Library;
use srdrums_core::sequencer::{BlockInput, Sequencer};
use srdrums_core::triggers::GateGenerator;

const FS: f64 = 48_000.0;
/// At 120 BPM a 16th note is exactly 6000 samples at 48 kHz.
const STEP: usize = 6000;
const BLOCK: usize = 512;

/// Runs `n` samples in blocks; `input(sample)` gives the block input at the
/// first sample of each block. Returns the hits: (sample, line), from the
/// rising edges of the gates.
fn run(
    lib: &Library,
    n: usize,
    mut input: impl FnMut(usize) -> BlockInput,
) -> Vec<(usize, Trigger)> {
    let mut seq = Sequencer::new();
    let mut gates = GateGenerator::new(FS);
    let mut previous = [false; 9];
    let mut hits = Vec::new();
    for i in 0..n {
        if i % BLOCK == 0 {
            let block = input(i);
            gates.set_tempo(block.tempo);
            seq.begin_block(&block);
        }
        seq.tick(lib, &mut gates);
        let g = gates.tick();
        for (k, (&now, &before)) in g.iter().zip(previous.iter()).enumerate() {
            if now && !before {
                hits.push((i, Trigger::ALL[k]));
            }
        }
        previous = g;
    }
    hits
}

fn standalone(group: usize, rhythm: usize) -> impl FnMut(usize) -> BlockInput {
    move |_| BlockInput {
        run: true,
        group,
        rhythm,
        pos_beats: None,
        tempo: 120.0,
        fs: FS,
    }
}

/// Hits of `cycles` cycles of a rhythm from step 0 at sample `start`, with
/// the 16th notes at `STEP` samples.
fn expected(
    lib: &Library,
    g: usize,
    r: usize,
    start: usize,
    first_step: usize,
    n: usize,
) -> Vec<(usize, Trigger)> {
    let steps = &lib.rhythm(g, r).unwrap().steps;
    let mut out = Vec::new();
    for j in 0..n {
        let k = (first_step + j) % steps.len();
        for (line, &hit) in steps[k].iter().enumerate() {
            if hit {
                out.push((start + j * STEP, Trigger::ALL[line]));
            }
        }
    }
    out
}

#[test]
fn standalone_plays_from_step_0_at_its_tempo() {
    let lib = Library::built_in().unwrap();
    // Bossa Nova (32 steps), two cycles.
    let n = 64 * STEP;
    let hits = run(&lib, n, standalone(0, 14));
    assert_eq!(hits, expected(&lib, 0, 14, 0, 0, 64));
    assert!(hits.len() > 50);
}

#[test]
fn with_integer_steps_the_timing_is_the_one_of_examples_sequencer() {
    // sr1978drums examples/sequencer: step = int(60 / bpm / 4 * fs) samples,
    // hit on the first sample of each step. At 120 BPM and 48 kHz the step
    // is an integer, so the two sequencers hit on the same samples.
    assert_eq!((60.0_f64 / 120.0 / 4.0 * FS) as usize, STEP);
    let lib = Library::built_in().unwrap();
    let hits = run(&lib, 48 * STEP, standalone(0, 0)); // Waltz, 24 steps
    assert_eq!(hits, expected(&lib, 0, 0, 0, 0, 48));
}

#[test]
fn the_daw_position_is_followed() {
    let lib = Library::built_in().unwrap();
    // The DAW starts at beat 10.1: the next 16th is at beat 10.25 (16th 41),
    // 0.15 beats = 3600 samples later (a beat is 24000 samples at 120 BPM).
    // Bossa Nova step 41 mod 32 = 9.
    let start_beats = 10.1;
    let per_sample = 120.0 / 60.0 / FS;
    let hits = run(&lib, 3600 + 32 * STEP, |i| BlockInput {
        run: true,
        group: 0,
        rhythm: 14,
        pos_beats: Some(start_beats + i as f64 * per_sample),
        tempo: 120.0,
        fs: FS,
    });
    assert_eq!(hits, expected(&lib, 0, 14, 3600, 9, 32));
}

#[test]
fn a_loop_back_to_the_start_hits_step_0_again() {
    let lib = Library::built_in().unwrap();
    let per_sample = 120.0 / 60.0 / FS;
    // Play one Bossa Nova cycle (32 · 6000 = 192000 samples, a multiple of
    // the block), then the DAW jumps back to 0.
    let lp = 32 * STEP;
    assert_eq!(lp % BLOCK, 0);
    let hits = run(&lib, 2 * lp, |i| BlockInput {
        run: true,
        group: 0,
        rhythm: 14,
        pos_beats: Some((i % lp) as f64 * per_sample),
        tempo: 120.0,
        fs: FS,
    });
    let once = expected(&lib, 0, 14, 0, 0, 32);
    let mut twice = once.clone();
    twice.extend(once.iter().map(|&(s, t)| (s + lp, t)));
    assert_eq!(hits, twice);
}

#[test]
fn a_new_rhythm_takes_over_at_the_end_of_the_cycle() {
    let lib = Library::built_in().unwrap();
    // Waltz (24 steps); Bossa Nova requested after 5 steps; it starts at
    // step 24, from its own step 0.
    let switch_at = 5 * STEP;
    let hits = run(&lib, 24 * STEP + 32 * STEP, |i| BlockInput {
        run: true,
        group: 0,
        rhythm: if i < switch_at { 0 } else { 14 },
        pos_beats: None,
        tempo: 120.0,
        fs: FS,
    });
    let mut expect = expected(&lib, 0, 0, 0, 0, 24);
    expect.extend(expected(&lib, 0, 14, 24 * STEP, 0, 32));
    assert_eq!(hits, expect);
}

#[test]
fn an_empty_slot_keeps_the_rhythm_being_played() {
    let lib = Library::built_in().unwrap();
    let hits = run(&lib, 48 * STEP, |i| BlockInput {
        run: true,
        group: 0,
        rhythm: if i < STEP { 0 } else { 31 },
        pos_beats: None,
        tempo: 120.0,
        fs: FS,
    });
    assert_eq!(hits, expected(&lib, 0, 0, 0, 0, 48));
    // An empty slot from the start: nothing plays.
    assert!(run(&lib, 4 * STEP, standalone(15, 0)).is_empty());
}

#[test]
fn stopped_it_does_not_hit_and_it_restarts_from_the_transport() {
    let lib = Library::built_in().unwrap();
    let off = 10 * STEP;
    let hits = run(&lib, off + 8 * STEP, |i| BlockInput {
        run: i >= off,
        group: 0,
        rhythm: 14,
        pos_beats: None,
        tempo: 120.0,
        fs: FS,
    });
    // The standalone counts from where it starts. The start falls inside a
    // block: it starts at the next block boundary.
    let start = off.div_ceil(BLOCK) * BLOCK;
    assert_eq!(hits, expected(&lib, 0, 14, start, 0, 8));
}
