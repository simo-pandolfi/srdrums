// srdrums - DIY 1978 Drums
// Copyright (c) 2026 Simone Pandolfi

//! From hits to gates: the fixed-length gate of each trigger line. Which
//! note hits which line is in [`crate::notemap`]. No nice-plug here.
//!
//! A hit turns its line's gate on for [`GATE_S`] (20 ms), like the M253 pulse
//! and rs1978drums `examples/sequencer` (`HIT_S`), whatever the note length:
//! note-offs and velocity are ignored (the circuit has no dynamics). A hit on
//! a line whose gate is still on restarts the 20 ms.

use rs1978drums::machine::{Gates, Trigger};

/// Gate length (s).
pub const GATE_S: f64 = 0.020;

/// Gate of each trigger line: on for a fixed number of samples after a hit.
#[derive(Debug, Clone)]
pub struct GateGenerator {
    /// Samples left with the gate on, per line ([`Trigger`] order).
    left: [u32; 9],
    /// Gate length (samples): `round(GATE_S · fs)`, as the sequencer.
    length: u32,
}

impl GateGenerator {
    /// All gates off, at sample rate `fs` (Hz).
    pub fn new(fs: f64) -> Self {
        Self {
            left: [0; 9],
            length: Self::length_at(fs),
        }
    }

    fn length_at(fs: f64) -> u32 {
        (GATE_S * fs).round() as u32
    }

    /// Gate length (samples).
    pub fn length(&self) -> u32 {
        self.length
    }

    /// New sample rate; all gates off.
    pub fn set_sample_rate(&mut self, fs: f64) {
        *self = Self::new(fs);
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
