// srdrums - DIY 1978 Drums
// Copyright (c) 2026 Simone Pandolfi
//
// SPDX-License-Identifier: MIT OR Apache-2.0

//! From hits to gates: the gate of each trigger line. Which note hits which
//! line is in [`crate::notemap`]. No nice-plug here.
//!
//! A hit turns its line's gate on for half a 16th note at the current tempo,
//! as the M252/M253 outputs: in SGS-ATES Technical Note 131, fig. 13, a step
//! lasts two clock periods and the output pulse one, from the start of the
//! step, whatever the duty cycle of the clock. In the PE 1978
//! circuit the clock is the CD4011 astable IC2a/IC2b (C2 0.1 µF, R2 + VR1).
//! The length is taken when the hit arrives: a tempo change does not stretch
//! a gate already on. MIDI notes give the same gate (note-offs and velocity
//! are ignored: the circuit has no dynamics). A hit on a line whose gate is
//! still on restarts it.

use sr1978drums::machine::{Gates, Trigger};

/// Tempo of a new generator (quarter notes per minute), until
/// [`GateGenerator::set_tempo`].
pub const DEFAULT_TEMPO: f64 = 120.0;

/// Gate length (s) at `tempo` (quarter notes per minute, at least 1, as the
/// sequencer): half a 16th note.
pub fn gate_seconds(tempo: f64) -> f64 {
    60.0 / tempo.max(1.0) / 8.0
}

/// Gate of each trigger line: on for half a 16th note after a hit.
#[derive(Debug, Clone)]
pub struct GateGenerator {
    /// Samples left with the gate on, per line ([`Trigger`] order).
    left: [u32; 9],
    /// Gate length (samples): `round(gate_seconds(tempo) · fs)`, at least 1.
    length: u32,
    /// Sample rate (Hz) and tempo (quarter notes per minute) of `length`.
    fs: f64,
    tempo: f64,
}

impl GateGenerator {
    /// All gates off, at sample rate `fs` (Hz) and [`DEFAULT_TEMPO`].
    pub fn new(fs: f64) -> Self {
        Self {
            left: [0; 9],
            length: Self::length_at(fs, DEFAULT_TEMPO),
            fs,
            tempo: DEFAULT_TEMPO,
        }
    }

    fn length_at(fs: f64, tempo: f64) -> u32 {
        ((gate_seconds(tempo) * fs).round() as u32).max(1)
    }

    /// Gate length (samples).
    pub fn length(&self) -> u32 {
        self.length
    }

    /// New sample rate; all gates off, the tempo kept.
    pub fn set_sample_rate(&mut self, fs: f64) {
        let tempo = self.tempo;
        *self = Self::new(fs);
        self.set_tempo(tempo);
    }

    /// Tempo (quarter notes per minute) of the next hits; the gates already on
    /// keep their length. Cheap when the tempo does not change: call it at
    /// every block. No allocation.
    #[inline]
    pub fn set_tempo(&mut self, tempo: f64) {
        if tempo != self.tempo {
            self.tempo = tempo;
            self.length = Self::length_at(self.fs, tempo);
        }
    }

    /// All gates off.
    pub fn reset(&mut self) {
        self.left = [0; 9];
    }

    /// A hit on `trigger`: its gate is on for the next [`Self::length`]
    /// samples, including the sample at which the hit arrives.
    #[inline]
    pub fn hit(&mut self, trigger: Trigger) {
        self.left[trigger as usize] = self.length;
    }

    /// Gates of the current sample; then one sample passes.
    #[inline]
    pub fn tick(&mut self) -> Gates {
        let mut gates = [false; 9];
        for (g, left) in gates.iter_mut().zip(self.left.iter_mut()) {
            *g = *left > 0;
            *left = left.saturating_sub(1);
        }
        gates
    }
}
