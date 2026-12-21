// srdrums - DIY 1978 Drums
// Copyright (c) 2026 Simone Pandolfi
//
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Engine without a host: rest, sample rate, mix against the sequencer of
//! sr1978drums, levels, trimmers.

use sr1978drums::machine::{Gates, Machine, STEM_NOISE, TonalVoice, Trigger};
use srdrums_core::engine::{
    Engine, LEVEL_MIN_DB, Levels, MASTER_GAIN, NO_GATES, STEM_GAINS, TrimmerPositions,
};

const FS: f64 = 48_000.0;

/// Gates of a test rhythm: every voice hit in turn, one every 2400 samples,
/// gate on for 960 samples (20 ms at 48 kHz, the gates of sr1978drums
/// `examples/sequencer`, against which the mix is compared).
fn gates(j: usize) -> Gates {
    let mut g = NO_GATES;
    if j % 2400 < 960 {
        g[(j / 2400) % 9] = true;
    }
    g
}

/// sr1978drums `examples/sequencer` (v0.1.0): `mix(&m, &Gains::default()) *
/// MASTER_GAIN`, without the clamp, with the noise gain of the plugin (3.0,
/// 02/D21-A; 1.2 in the sequencer). Written out again here, independently
/// of the engine.
fn sequencer_sample(m: &mut Machine, g: &Gates) -> f64 {
    m.tick(g);
    let s = m.stems();
    let (gn, gt) = m.bus_gains();
    let mix = s[TonalVoice::Bd as usize] * 1.0 * gt
        + s[TonalVoice::Cl as usize] * 1.0 * gt
        + s[TonalVoice::Lb as usize] * 1.0 * gt
        + s[TonalVoice::Cd as usize] * 1.0 * gt
        + s[STEM_NOISE] * 3.0 * gn
        + s[TonalVoice::Hb as usize] * 1.0 * gt;
    mix * 2.8
}

#[test]
fn constants_match_the_sequencer_but_the_noise_gain() {
    // py78drums GAIN, except the noise section: 3.0 instead of 1.2 (02/D21-A).
    assert_eq!(STEM_GAINS, [1.0, 1.0, 1.0, 1.0, 1.0, 3.0]);
    assert_eq!(MASTER_GAIN, 2.8);
    assert_eq!(Trigger::ALL.len(), 9);
}

#[test]
fn at_rest_the_output_is_silent_and_finite() {
    for fs in [44100.0, 48000.0, 96000.0] {
        let mut engine = Engine::new(fs);
        let mut block = [0.0f32; 512];
        let mut peak = 0.0f32;
        for _ in 0..(fs as usize / 512) {
            engine.render(&NO_GATES, &Levels::UNITY, &mut block);
            for &s in &block {
                assert!(s.is_finite(), "fs = {fs}: non-finite sample");
                peak = peak.max(s.abs());
            }
        }
        assert!(peak < 1e-6, "fs = {fs}: peak at rest {peak}");
    }
}

#[test]
fn sample_rate_change_and_reset_keep_the_trimmers() {
    let mut engine = Engine::new(FS);
    let mut t = TrimmerPositions::default();
    t.vr4[TonalVoice::Bd as usize] = 0.25;
    engine.set_trimmers(&t);
    engine.set_sample_rate(96000.0);
    assert_eq!(engine.sample_rate(), 96000.0);
    engine.reset();
    assert_eq!(engine.sample_rate(), 96000.0);
    assert_eq!(engine.trimmers(), t);
}

#[test]
fn at_unity_levels_the_output_is_the_sequencer_mix() {
    let mut engine = Engine::new(FS);
    let mut reference = Machine::new(FS);
    let mut peak = 0.0f32;
    for j in 0..(9 * 2400) {
        let g = gates(j);
        let out = engine.tick(&g, &Levels::UNITY);
        let expect = sequencer_sample(&mut reference, &g) as f32;
        assert_eq!(
            out.to_bits(),
            expect.to_bits(),
            "sample {j}: {out} != {expect}"
        );
        peak = peak.max(out.abs());
    }
    assert!(peak > 0.01, "the test rhythm is silent (peak {peak})");
}

#[test]
fn master_level_scales_the_output() {
    let mut unity = Engine::new(FS);
    let mut half = Engine::new(FS);
    let levels = Levels {
        master: 0.5,
        ..Levels::UNITY
    };
    for j in 0..(9 * 2400) {
        let g = gates(j);
        let a = unity.tick(&g, &Levels::UNITY);
        let b = half.tick(&g, &levels);
        assert_eq!(b, a * 0.5, "sample {j}");
    }
}

#[test]
fn the_lowest_level_mutes() {
    let min = 10f32.powf(LEVEL_MIN_DB / 20.0);
    let mut engine = Engine::new(FS);
    let master_muted = Levels {
        master: min,
        ..Levels::UNITY
    };
    let stems_muted = Levels {
        stems: [min; 6],
        master: 1.0,
    };
    for j in 0..(9 * 2400) {
        let g = gates(j);
        assert_eq!(engine.tick(&g, &master_muted), 0.0, "master, sample {j}");
    }
    let mut engine = Engine::new(FS);
    for j in 0..(9 * 2400) {
        let g = gates(j);
        assert_eq!(engine.tick(&g, &stems_muted), 0.0, "stems, sample {j}");
    }
}

#[test]
fn default_trimmers_leave_the_machine_untouched_and_a_change_is_heard() {
    let mut fresh = Engine::new(FS);
    let mut same = Engine::new(FS);
    same.set_trimmers(&TrimmerPositions::default());
    let mut longer = Engine::new(FS);
    let mut t = TrimmerPositions::default();
    t.vr4[TonalVoice::Bd as usize] = 0.38; // 178.6 kΩ, below self-oscillation
    longer.set_trimmers(&t);

    let bd_once = |j: usize| {
        let mut g = NO_GATES;
        g[Trigger::Bd as usize] = j < 960;
        g
    };
    let mut differs = false;
    for j in 0..48_000 {
        let g = bd_once(j);
        let a = fresh.tick(&g, &Levels::UNITY);
        let b = same.tick(&g, &Levels::UNITY);
        let c = longer.tick(&g, &Levels::UNITY);
        assert_eq!(a.to_bits(), b.to_bits(), "sample {j}");
        differs |= a != c;
    }
    assert!(differs, "VR4 change not heard");
}
