// srdrums - DIY 1978 Drums
// Copyright (c) 2026 Simone Pandolfi
//
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The rhythm sequencer (02/D16-A, 02/D19-A, 02/D20-A). No nice-plug here.
//!
//! The position is counted in quarter notes; a step is a 16th note. At the
//! start of each block the container gives the position of its transport
//! (the DAW's), or none (the standalone: the sequencer counts from where it
//! started). A step is hit on the sample at which the position crosses a 16th
//! note: starting, looping or jumping in the middle of a step waits for the
//! next one. The step of the rhythm is the number of 16ths since the origin,
//! modulo its length; the origin is the start of the song (0) when the
//! sequencer starts, and the step where a new rhythm takes over, which
//! happens at the end of a cycle of the rhythm being played.

use sr1978drums::machine::Trigger;

use crate::rhythms::Library;
use crate::triggers::GateGenerator;

/// Margin on the crossing of a 16th note (in 16ths), for the rounding of
/// the position: far below one sample (above 1e-4 16ths up to 300 BPM at
/// 192 kHz).
const EPS_16TH: f64 = 1e-9;

/// What the container gives at the start of each block.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlockInput {
    /// Whether the sequencer plays (switch on, and the DAW's transport
    /// playing).
    pub run: bool,
    /// Requested group and rhythm (parameters `group`, `rhythm`).
    pub group: usize,
    pub rhythm: usize,
    /// Position of the transport at the first sample of the block (quarter
    /// notes), or `None` to keep counting.
    pub pos_beats: Option<f64>,
    /// Tempo (quarter notes per minute).
    pub tempo: f64,
    /// Sample rate (Hz).
    pub fs: f64,
}

/// The sequencer.
#[derive(Debug, Clone, Default)]
pub struct Sequencer {
    running: bool,
    /// Group and rhythm being played.
    playing: Option<(usize, usize)>,
    /// Requested group and rhythm.
    requested: (usize, usize),
    /// Position (quarter notes) at the start of the block, and samples
    /// since then: the position is `block_pos + n · step_per_sample`, with no
    /// rounding piling up from sample to sample.
    block_pos: f64,
    n: u32,
    /// Quarter notes per sample.
    step_per_sample: f64,
    /// 16th note of the last sample, to see the crossings.
    last_16th: Option<i64>,
    /// 16th note where the rhythm being played started its cycles.
    origin: i64,
}

impl Sequencer {
    pub fn new() -> Self {
        Self::default()
    }

    /// Group and rhythm being played, if any.
    pub fn playing(&self) -> Option<(usize, usize)> {
        self.playing
    }

    /// Stop and forget the position (on reset).
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Start of a block.
    pub fn begin_block(&mut self, input: &BlockInput) {
        self.requested = (input.group, input.rhythm);
        let pos = self.block_pos + f64::from(self.n) * self.step_per_sample;
        self.step_per_sample = input.tempo.max(1.0) / 60.0 / input.fs;
        self.n = 0;
        if !input.run {
            self.running = false;
            self.playing = None;
            self.last_16th = None;
            return;
        }
        if !self.running {
            self.running = true;
            self.playing = None;
            self.last_16th = None;
            self.origin = 0;
            self.block_pos = input.pos_beats.unwrap_or(0.0);
        } else {
            self.block_pos = input.pos_beats.unwrap_or(pos);
        }
    }

    /// One sample: hit the lines of a step when the position crosses a 16th
    /// note. No allocation.
    #[inline]
    pub fn tick(&mut self, lib: &Library, gates: &mut GateGenerator) {
        if !self.running {
            return;
        }
        let x = (self.block_pos + f64::from(self.n) * self.step_per_sample) * 4.0 + EPS_16TH;
        let sixteenth = x.floor() as i64;
        let crossed = self.last_16th != Some(sixteenth)
            && x - (sixteenth as f64) < self.step_per_sample * 4.0;
        self.last_16th = Some(sixteenth);
        self.n = self.n.saturating_add(1);
        if !crossed {
            return;
        }
        // A new rhythm takes over at the end of a cycle (or at the start).
        let at_cycle_start = match self.playing.and_then(|(g, r)| lib.rhythm(g, r)) {
            Some(r) => (sixteenth - self.origin).rem_euclid(r.steps.len() as i64) == 0,
            None => true,
        };
        if at_cycle_start && self.playing != Some(self.requested) {
            let (g, r) = self.requested;
            if lib.rhythm(g, r).is_some() {
                if self.playing.is_some() {
                    self.origin = sixteenth;
                }
                self.playing = Some((g, r));
            }
        }
        let Some(rhythm) = self.playing.and_then(|(g, r)| lib.rhythm(g, r)) else {
            return;
        };
        let k = (sixteenth - self.origin).rem_euclid(rhythm.steps.len() as i64) as usize;
        for (line, &hit) in rhythm.steps[k].iter().enumerate() {
            if hit {
                gates.hit(Trigger::ALL[line]);
            }
        }
    }
}
