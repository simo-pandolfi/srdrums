// srdrums - DIY 1978 Drums
// Copyright (c) 2026 Simone Pandolfi
//
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Gates without a host (02/D13-A); half a 16th note at the tempo.

use sr1978drums::machine::Trigger;
use srdrums_core::triggers::{DEFAULT_TEMPO, GateGenerator, gate_seconds};

/// Samples with the gate of `line` on, from now.
fn on_for(g: &mut GateGenerator, line: Trigger) -> usize {
    (0..1_000_000)
        .take_while(|_| g.tick()[line as usize])
        .count()
}

#[test]
fn gate_length_is_half_a_16th_note() {
    assert_eq!(DEFAULT_TEMPO, 120.0);
    assert_eq!(gate_seconds(120.0), 0.0625);
    assert_eq!(gate_seconds(60.0), 0.125);
    // Below 1 quarter note per minute: as at 1, as the sequencer.
    assert_eq!(gate_seconds(0.0), 7.5);
    assert_eq!(gate_seconds(-5.0), 7.5);

    assert_eq!(GateGenerator::new(44100.0).length(), 2756); // 2756.25
    assert_eq!(GateGenerator::new(48000.0).length(), 3000);
    assert_eq!(GateGenerator::new(96000.0).length(), 6000);

    let mut g = GateGenerator::new(48000.0);
    g.set_tempo(60.0);
    assert_eq!(g.length(), 6000);
    g.set_tempo(200.0);
    assert_eq!(g.length(), 1800);
    // A new sample rate keeps the tempo.
    g.set_sample_rate(96000.0);
    assert_eq!(g.length(), 3600);
}

#[test]
fn a_hit_holds_the_gate_for_its_length_and_a_new_hit_restarts_it() {
    let mut g = GateGenerator::new(48000.0);
    g.hit(Trigger::Bd);
    for j in 0..3000 {
        let gates = g.tick();
        assert!(gates[Trigger::Bd as usize], "sample {j}");
        assert_eq!(gates.iter().filter(|&&x| x).count(), 1, "sample {j}");
    }
    assert!(!g.tick()[Trigger::Bd as usize]);

    g.hit(Trigger::Bd);
    for _ in 0..500 {
        g.tick();
    }
    g.hit(Trigger::Bd); // same line: restarts
    assert_eq!(on_for(&mut g, Trigger::Bd), 3000);
}

#[test]
fn a_tempo_change_does_not_stretch_a_gate_already_on() {
    let mut g = GateGenerator::new(48000.0);
    g.hit(Trigger::Mr);
    for _ in 0..1000 {
        g.tick();
    }
    g.set_tempo(60.0);
    assert_eq!(on_for(&mut g, Trigger::Mr), 2000);
    g.hit(Trigger::Mr);
    assert_eq!(on_for(&mut g, Trigger::Mr), 6000);
}

#[test]
fn reset() {
    let mut g = GateGenerator::new(48000.0);
    assert_eq!(g.tick(), [false; 9]);
    g.hit(Trigger::Cl);
    g.reset();
    assert_eq!(g.tick(), [false; 9]);
}

#[test]
fn hits_every_step_give_gates_of_half_the_step() {
    // A hit every 16th note at 120 BPM (6000 samples at 48 kHz), line
    // (j / 6000) % 9: the gate is on for the first half of each step.
    let mut g = GateGenerator::new(48000.0);
    for j in 0..(9 * 6000) {
        if j % 6000 == 0 {
            g.hit(Trigger::ALL[(j / 6000) % 9]);
        }
        let mut expect = [false; 9];
        if j % 6000 < 3000 {
            expect[Trigger::ALL[(j / 6000) % 9] as usize] = true;
        }
        assert_eq!(g.tick(), expect, "sample {j}");
    }
}
