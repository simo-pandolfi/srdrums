// srdrums - DIY 1978 Drums
// Copyright (c) 2026 Simone Pandolfi
//
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The engine: drives the drum machine and mixes its stems. No nice-plug here.
//!
//! The mix is the one of sr1978drums `examples/sequencer` (v0.1.0, `engine.rs`:
//! `mix`, `Gains::default`, `MASTER_GAIN`), kept in the plugin (02/D9) and
//! extended with the user levels: with every level at 1 (0 dB) the output is
//! the sequencer output without its `clamp` (no output stage, 02/D10), except
//! for the gain of the noise section (3.0 instead of 1.2, 02/D21-A).

use sr1978drums::machine::{Gates, Machine, STEM_NOISE, TonalVoice, Trimmers};

/// Gates all off.
pub const NO_GATES: Gates = [false; 9];

/// Resistance of VR4, the decay trimmer of the tonal voices, wired as a
/// variable resistor (Ω): 470 kΩ in all five voices (PE 1978, page 24).
pub const VR4_POT: f64 = 470e3;

/// Mix gains of the stems at 0 dB, in [`Machine::stems`] order (bd, cl, lb,
/// cd, hb, noise): py78drums `GAIN` (sr1978drums `examples/sequencer`
/// `Gains::default`) for the tonal voices; the noise section at 3.0 instead
/// of 1.2, balanced by ear (02/D21-A, 2026-12-05).
pub const STEM_GAINS: [f64; 6] = [1.0, 1.0, 1.0, 1.0, 1.0, 3.0];

/// Bus-to-output factor at master 0 dB: sr1978drums `examples/sequencer`
/// `MASTER_GAIN` (01/D42-A).
pub const MASTER_GAIN: f64 = 2.8;

/// Lowest level (dB): at or below it the level is 0 (muted).
pub const LEVEL_MIN_DB: f32 = -60.0;
/// Highest level (dB).
pub const LEVEL_MAX_DB: f32 = 12.0;
/// Linear level at or below which the output is muted: −59.95 dB, half a
/// tenth of a dB above [`LEVEL_MIN_DB`], so that every level shown as
/// `-60.0 dB` (one decimal) is muted and shown as `-inf dB`: the text of a
/// level reads back to the same text (clap-validator `param-conversions`).
pub const MUTE_GAIN: f32 = 0.001_005_773;

/// User levels, linear (1 = 0 dB), read once per sample.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Levels {
    /// Levels of the stems, [`Machine::stems`] order (bd, cl, lb, cd, hb,
    /// noise).
    pub stems: [f32; 6],
    /// Master level.
    pub master: f32,
}

impl Levels {
    /// Every level at 0 dB.
    pub const UNITY: Self = Self {
        stems: [1.0; 6],
        master: 1.0,
    };
}

/// Trimmer wiper positions, 0 to 1, as the user sets them (02/D8).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrimmerPositions {
    /// VR4 of each tonal voice, [`TonalVoice`] order (bd, cl, lb, cd, hb):
    /// position × [`VR4_POT`] is the resistance.
    pub vr4: [f32; 5],
    /// VR8 wiper.
    pub vr8: f32,
    /// VR9 wiper.
    pub vr9: f32,
}

impl Default for TrimmerPositions {
    /// The py78drums trimmer values (sr1978drums `Trimmers::default`) as
    /// positions.
    fn default() -> Self {
        let t = Trimmers::default();
        Self {
            vr4: t.vr4.map(|r| (r / VR4_POT) as f32),
            vr8: t.vr8 as f32,
            vr9: t.vr9 as f32,
        }
    }
}

/// The drum machine and its mix.
pub struct Engine {
    /// Boxed: `Machine` is about 56 KB (sandbox, sr1978drums 0.1.0), so the
    /// structs that hold the engine stay small when the container moves them.
    machine: Box<Machine>,
    /// Trimmer positions applied to the machine. They start at the default
    /// positions without applying them: the machine keeps the exact library
    /// values until a position changes (the `f32` positions do not convert
    /// back to the same resistances).
    trimmers: TrimmerPositions,
}

impl Engine {
    /// Engine at sample rate `fs` (Hz), at rest, default trimmers.
    ///
    /// Recomputes every operating point (about 0.1 ms on the sandbox): call
    /// it outside the audio thread.
    pub fn new(fs: f64) -> Self {
        Self {
            machine: Box::new(Machine::new(fs)),
            trimmers: TrimmerPositions::default(),
        }
    }

    /// Sample rate (Hz).
    pub fn sample_rate(&self) -> f64 {
        self.machine.sample_rate()
    }

    /// Change the sample rate; the machine goes back to rest and keeps its
    /// trimmers. Allocates nothing but recomputes every operating point:
    /// call it outside the audio thread.
    pub fn set_sample_rate(&mut self, fs: f64) {
        self.machine.set_sample_rate(fs);
    }

    /// Back to rest, same sample rate and trimmers. Allocates nothing;
    /// recomputes the operating points (about 0.05 ms on the sandbox).
    pub fn reset(&mut self) {
        self.machine.reset();
    }

    /// Trimmer positions in use.
    pub fn trimmers(&self) -> TrimmerPositions {
        self.trimmers
    }

    /// Apply the trimmer positions that changed. Cheap (the machine
    /// recomputes lazily, well under 1 µs per change on the sandbox): call
    /// it once per block.
    pub fn set_trimmers(&mut self, t: &TrimmerPositions) {
        for v in TonalVoice::ALL {
            let k = v as usize;
            if t.vr4[k] != self.trimmers.vr4[k] {
                self.machine.set_vr4(v, f64::from(t.vr4[k]) * VR4_POT);
            }
        }
        if t.vr8 != self.trimmers.vr8 {
            self.machine.set_vr8(f64::from(t.vr8));
        }
        if t.vr9 != self.trimmers.vr9 {
            self.machine.set_vr9(f64::from(t.vr9));
        }
        self.trimmers = *t;
    }

    /// One sample: the machine with `gates`, mixed with `levels`.
    ///
    /// No allocation, lock or dynamic dispatch.
    #[inline]
    pub fn tick(&mut self, gates: &Gates, levels: &Levels) -> f32 {
        self.machine.tick(gates);
        let master = gain(levels.master);
        (mix(&self.machine, &levels.stems) * MASTER_GAIN * master) as f32
    }

    /// `out.len()` samples with constant `gates` and `levels`.
    pub fn render(&mut self, gates: &Gates, levels: &Levels, out: &mut [f32]) {
        for s in out.iter_mut() {
            *s = self.tick(gates, levels);
        }
    }
}

/// User level as a factor: 0 at or below [`MUTE_GAIN`].
#[inline]
fn gain(level: f32) -> f64 {
    if level <= MUTE_GAIN {
        0.0
    } else {
        f64::from(level)
    }
}

/// Bus with the mix gains and the user levels: sr1978drums
/// `examples/sequencer` `mix` (stem × GAIN × bus load gain, summed in the
/// order bd, cl, lb, cd, noise, hb), each term multiplied last by its user
/// level (exact when the level is 1).
#[inline]
fn mix(m: &Machine, levels: &[f32; 6]) -> f64 {
    let s = m.stems();
    let (gn, gt) = m.bus_gains();
    let term = |k: usize, g_bus: f64| s[k] * STEM_GAINS[k] * g_bus * gain(levels[k]);
    term(TonalVoice::Bd as usize, gt)
        + term(TonalVoice::Cl as usize, gt)
        + term(TonalVoice::Lb as usize, gt)
        + term(TonalVoice::Cd as usize, gt)
        + term(STEM_NOISE, gn)
        + term(TonalVoice::Hb as usize, gt)
}
