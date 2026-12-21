// srdrums - DIY 1978 Drums
// Copyright (c) 2026 Simone Pandolfi
//
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Parameters of DIY 1978 Drums (02/D3bis-A): the single definition, shared by
//! every container.
//!
//! * Levels (02/D7-A, 02/D8): automatable, in dB relative to the mix of
//!   sr1978drums `examples/sequencer` (0 dB on a stem is its py78drums `GAIN`,
//!   0 dB on the master is `MASTER_GAIN`); from [`LEVEL_MIN_DB`] (muted) to
//!   [`LEVEL_MAX_DB`]; logarithmic smoothing, applied per sample.
//! * Sequencer (02/D18-A, 02/D20-A): `seq.on` and the `seq.group` and
//!   `seq.rhythm` positions, automatable; `seq.tempo`, hidden from the host, used by the
//!   standalone only (the plugin follows the DAW's tempo). Group and rhythm
//!   show their names, read from the rhythm library ([`RhythmNames`]).
//! * Trimmers: not automatable, wiper position 0 to 1, no smoothing, applied
//!   at the start of each block; VR4 is position ×
//!   [`VR4_POT`](crate::engine::VR4_POT).
//!
//! The ids are a contract with the projects saved by the hosts: once released
//! they never change (02/D5). They come from the structure below
//! (`#[derive(SrParams)]` of srparams, 03/D34-C, D35-A), in the convention of
//! srparams (03/D27-C, D28): `module.name`, or `module[i].name` for a module
//! with several instances, `i` from 1. The modules are the circuits of the
//! drum machine, `pe78tonal[1..=5]` (BD, CL, LB, CD, HB: instance `i` is at
//! position `i - 1`, the discriminant of its
//! [`TonalVoice`](sr1978drums::machine::TonalVoice)) and `pe78noise`, plus
//! `seq` and `master`. A field renamed here changes an id: `tests/params.rs` keeps the
//! list.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, RwLock};

use nice_plug::prelude::*;
use srparams::SrParams;

use crate::engine::{LEVEL_MAX_DB, LEVEL_MIN_DB, Levels, MUTE_GAIN, TrimmerPositions};
use crate::rhythms::{Library, MAX_GROUPS, MAX_RHYTHMS};

/// Smoothing time of the levels (ms).
pub const LEVEL_SMOOTHING_MS: f32 = 20.0;

/// Tempo of the standalone sequencer: range and default (BPM), the default
/// of sr1978drums `examples/sequencer`.
pub const TEMPO_MIN: f32 = 40.0;
pub const TEMPO_MAX: f32 = 240.0;
pub const TEMPO_DEFAULT: f32 = 100.0;

/// Text shown for an empty group or rhythm position.
pub const EMPTY_SLOT: &str = "—";

/// Names of the groups and rhythms, for the text of the `group` and `rhythm`
/// parameters. Written when the library is loaded (not on the audio thread),
/// read by the host's and the editor's threads.
#[derive(Debug, Default)]
pub struct RhythmNames {
    groups: RwLock<Vec<(String, Vec<String>)>>,
    /// Value of the `group` parameter, kept by its callback: the text of
    /// `rhythm` depends on it.
    group: AtomicUsize,
}

impl RhythmNames {
    /// Names of the groups and rhythms of `lib`.
    pub fn of(lib: &Library) -> Self {
        Self {
            groups: RwLock::new(lib.names()),
            group: AtomicUsize::new(0),
        }
    }

    /// Replace the names (a new library).
    pub fn set(&self, lib: &Library) {
        if let Ok(mut g) = self.groups.write() {
            *g = lib.names();
        }
    }

    /// Name of group `g`.
    pub fn group_name(&self, g: usize) -> String {
        self.groups
            .read()
            .ok()
            .and_then(|n| n.get(g).map(|(name, _)| name.clone()))
            .unwrap_or_else(|| EMPTY_SLOT.to_string())
    }

    /// Position of a group from its text: its name (case not significant),
    /// its number, or [`EMPTY_SLOT`] for the first empty position.
    pub fn parse_group(&self, text: &str) -> Option<i32> {
        let n = self.groups.read().ok()?;
        let names: Vec<&str> = n.iter().map(|(g, _)| g.as_str()).collect();
        parse_slot(text, &names, MAX_GROUPS)
    }

    /// Position of a rhythm of the selected group from its text, as
    /// [`Self::parse_group`].
    pub fn parse_rhythm(&self, text: &str) -> Option<i32> {
        let g = self.group.load(Ordering::Relaxed);
        let n = self.groups.read().ok()?;
        let names: Vec<&str> = n
            .get(g)
            .map(|(_, rs)| rs.iter().map(String::as_str).collect())
            .unwrap_or_default();
        parse_slot(text, &names, MAX_RHYTHMS)
    }

    /// Name of rhythm `r` of the group selected by the `group` parameter.
    pub fn rhythm_name(&self, r: usize) -> String {
        let g = self.group.load(Ordering::Relaxed);
        self.groups
            .read()
            .ok()
            .and_then(|n| n.get(g).and_then(|(_, rs)| rs.get(r).cloned()))
            .unwrap_or_else(|| EMPTY_SLOT.to_string())
    }
}

/// Position from a name, a number or [`EMPTY_SLOT`] (the first position
/// after the names), within `0..max`.
fn parse_slot(text: &str, names: &[&str], max: usize) -> Option<i32> {
    let text = text.trim();
    let i = if text == EMPTY_SLOT {
        names.len()
    } else if let Some(i) = names.iter().position(|n| n.eq_ignore_ascii_case(text)) {
        i
    } else {
        text.parse::<usize>().ok()?
    };
    (i < max).then_some(i as i32)
}

/// Names of the tonal voices, in
/// [`TonalVoice`](sr1978drums::machine::TonalVoice) order: parameter names shown
/// by the host, and the groups of `pe78tonal` (`tests/params.rs` checks that
/// they match).
pub const TONAL_NAMES: [&str; 5] = ["BD", "CL", "LB", "CD", "HB"];

/// Sequencer (`seq`).
#[derive(SrParams)]
pub struct Seq {
    pub on: BoolParam,
    pub group: IntParam,
    pub rhythm: IntParam,
    /// Standalone only, hidden from the host.
    pub tempo: FloatParam,
}

/// Master output (`master`).
#[derive(SrParams)]
pub struct Master {
    pub level: FloatParam,
}

/// A tonal voice (`pe78tonal[i]`): its stem level and its VR4.
#[derive(SrParams)]
pub struct Pe78Tonal {
    pub level: FloatParam,
    pub vr4: FloatParam,
}

/// The noise section (`pe78noise`): its stem level, VR8 and VR9.
#[derive(SrParams)]
pub struct Pe78Noise {
    pub level: FloatParam,
    pub vr8: FloatParam,
    pub vr9: FloatParam,
}

/// The parameters of the plugin.
#[derive(SrParams)]
#[srparams(root)]
pub struct DrumsParams {
    #[srparams(group = "Sequencer")]
    pub seq: Seq,
    #[srparams(group = "Master")]
    pub master: Master,
    /// Instance `i` at position `i - 1`, the discriminant of its
    /// [`TonalVoice`](sr1978drums::machine::TonalVoice).
    #[srparams(groups = ["BD", "CL", "LB", "CD", "HB"])]
    pub pe78tonal: [Pe78Tonal; 5],
    #[srparams(group = "Noise")]
    pub pe78noise: Pe78Noise,
}

impl Default for DrumsParams {
    /// Parameters with the names of the built-in rhythm groups.
    fn default() -> Self {
        let lib = Library::built_in().unwrap_or_default();
        Self::new(Arc::new(RhythmNames::of(&lib)))
    }
}

impl DrumsParams {
    /// Parameters whose `group` and `rhythm` show the names in `names`.
    pub fn new(names: Arc<RhythmNames>) -> Self {
        let t = TrimmerPositions::default();
        let group_names = names.clone();
        let group_parse = names.clone();
        let group_callback = names.clone();
        let rhythm_names = names.clone();
        let rhythm_parse = names;
        let seq = Seq {
            on: BoolParam::new("Sequencer", false),
            group: IntParam::new(
                "Group",
                0,
                IntRange::Linear {
                    min: 0,
                    max: MAX_GROUPS as i32 - 1,
                },
            )
            .with_value_to_string(Arc::new(move |g| group_names.group_name(g.max(0) as usize)))
            .with_string_to_value(Arc::new(move |s| group_parse.parse_group(s)))
            .with_callback(Arc::new(move |g| {
                group_callback
                    .group
                    .store(g.max(0) as usize, Ordering::Relaxed)
            })),
            rhythm: IntParam::new(
                "Rhythm",
                0,
                IntRange::Linear {
                    min: 0,
                    max: MAX_RHYTHMS as i32 - 1,
                },
            )
            .with_value_to_string(Arc::new(move |r| {
                rhythm_names.rhythm_name(r.max(0) as usize)
            }))
            .with_string_to_value(Arc::new(move |s| rhythm_parse.parse_rhythm(s))),
            tempo: FloatParam::new(
                "Tempo",
                TEMPO_DEFAULT,
                FloatRange::Linear {
                    min: TEMPO_MIN,
                    max: TEMPO_MAX,
                },
            )
            .with_step_size(0.1)
            .with_unit(" BPM")
            .non_automatable()
            .hide(),
        };
        Self {
            seq,
            master: Master {
                level: level("Master"),
            },
            // Position i: the TonalVoice with discriminant i.
            pe78tonal: std::array::from_fn(|i| Pe78Tonal {
                level: level(&format!("{} level", TONAL_NAMES[i])),
                vr4: trimmer(&format!("{} decay (VR4)", TONAL_NAMES[i]), t.vr4[i]),
            }),
            pe78noise: Pe78Noise {
                level: level("Noise level"),
                vr8: trimmer("Noise level (VR8)", t.vr8),
                vr9: trimmer("Snare/cymbals balance (VR9)", t.vr9),
            },
        }
    }
}

impl DrumsParams {
    /// Next smoothed value of every level (call once per sample, on the
    /// audio thread).
    #[inline]
    pub fn next_levels(&self) -> Levels {
        let t = &self.pe78tonal;
        Levels {
            stems: [
                t[0].level.smoothed.next(),
                t[1].level.smoothed.next(),
                t[2].level.smoothed.next(),
                t[3].level.smoothed.next(),
                t[4].level.smoothed.next(),
                self.pe78noise.level.smoothed.next(),
            ],
            master: self.master.level.smoothed.next(),
        }
    }

    /// Current trimmer positions (call once per block).
    pub fn trimmer_positions(&self) -> TrimmerPositions {
        TrimmerPositions {
            vr4: self.pe78tonal.each_ref().map(|m| m.vr4.value()),
            vr8: self.pe78noise.vr8.value(),
            vr9: self.pe78noise.vr9.value(),
        }
    }
}

/// A level: linear gain, shown and typed in dB, 0 dB by default. At the
/// minimum the voice is muted and the text is `Off` (03/D51-A); `Off` and
/// `-inf` are read back as the minimum. The unit is part of the text, so that
/// `Off` has none.
fn level(name: &str) -> FloatParam {
    FloatParam::new(
        name,
        1.0,
        FloatRange::Skewed {
            min: util::db_to_gain(LEVEL_MIN_DB),
            max: util::db_to_gain(LEVEL_MAX_DB),
            factor: FloatRange::gain_skew_factor(LEVEL_MIN_DB, LEVEL_MAX_DB),
        },
    )
    .with_smoother(SmoothingStyle::Logarithmic(LEVEL_SMOOTHING_MS))
    .with_value_to_string(Arc::new(|g| {
        if g <= MUTE_GAIN {
            String::from("Off")
        } else {
            // Rounded first, + 0.0 turns -0.0 into 0.0: "-0.0" would not
            // read back to the same text.
            let db = (util::gain_to_db(g) * 10.0).round() / 10.0 + 0.0;
            format!("{db:.1} dB")
        }
    }))
    .with_string_to_value(Arc::new(|s| {
        let s = s.trim();
        if s.eq_ignore_ascii_case("off") || s.eq_ignore_ascii_case("-inf") {
            Some(0.0)
        } else {
            (formatters::s2v_f32_gain_to_db())(s)
        }
    }))
}

/// A trimmer: wiper position 0 to 1, not automatable, no smoothing.
fn trimmer(name: &str, default: f32) -> FloatParam {
    FloatParam::new(name, default, FloatRange::Linear { min: 0.0, max: 1.0 }).non_automatable()
}
