// srdrums - DIY 1978 Drums
// Copyright (c) 2026 Simone Pandolfi

//! Gates without a host (02/D13-A).

use rs1978drums::machine::Trigger;
use srdrums_core::triggers::GateGenerator;

#[test]
fn gate_length_is_20_ms() {
    assert_eq!(GateGenerator::new(44100.0).length(), 882);
    assert_eq!(GateGenerator::new(48000.0).length(), 960);
    assert_eq!(GateGenerator::new(96000.0).length(), 1920);
    let mut g = GateGenerator::new(48000.0);
    g.set_sample_rate(96000.0);
    assert_eq!(g.length(), 1920);
}

#[test]
fn a_hit_holds_the_gate_for_its_length_and_a_new_hit_restarts_it() {
    let mut g = GateGenerator::new(48000.0);
    g.hit(Trigger::Bd);
    for j in 0..960 {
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
    let on = (0..2000)
        .take_while(|_| g.tick()[Trigger::Bd as usize])
        .count();
    assert_eq!(on, 960);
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
fn hits_every_step_give_the_sequencer_gates() {
    // The test rhythm of tests/engine.rs: line (j / 2400) % 9 hit at each
    // multiple of 2400 samples, gate on for 960 samples (48 kHz).
    let mut g = GateGenerator::new(48000.0);
    for j in 0..(9 * 2400) {
        if j % 2400 == 0 {
            g.hit(Trigger::ALL[(j / 2400) % 9]);
        }
        let mut expect = [false; 9];
        if j % 2400 < 960 {
            expect[Trigger::ALL[(j / 2400) % 9] as usize] = true;
        }
        assert_eq!(g.tick(), expect, "sample {j}");
    }
}
