// srdrums - DIY 1978 Drums
// Copyright (c) 2026 Simone Pandolfi

//! Parameters of DIY 1978 Drums (02/D3bis-A): the single definition, shared by
//! every container.
//!
//! * Levels (02/D7-A, 02/D8): automatable, in dB relative to the mix of
//!   rs1978drums `examples/sequencer` (0 dB on a stem is its py78drums `GAIN`,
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
//! The `#[id = "…"]` are a contract with the projects saved by the hosts: once
//! released they never change (02/D5). They follow the convention of srparams
//! (03/D27-C, D28): `module.name`, or `module[i].name` for a module with several
//! instances, `i` from 1. The modules are the circuits of the drum machine:
//! `pe78tonal[1..=5]` (BD, CL, LB, CD, HB, the order of
//! [`TonalVoice`]), `pe78noise`; and `seq`, `master`. The field names below are
//! the code's own and need not follow the ids.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, RwLock};

use nice_plug::prelude::*;
use rs1978drums::machine::TonalVoice;

use crate::engine::{LEVEL_MAX_DB, LEVEL_MIN_DB, Levels, MUTE_GAIN, TrimmerPositions};
use crate::rhythms::{Library, MAX_GROUPS, MAX_RHYTHMS};

/// Smoothing time of the levels (ms).
pub const LEVEL_SMOOTHING_MS: f32 = 20.0;

/// Tempo of the standalone sequencer: range and default (BPM), the default
/// of rs1978drums `examples/sequencer`.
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

/// The parameters of the plugin.
#[derive(Params)]
pub struct DrumsParams {
    #[id = "seq.on"]
    pub seq_on: BoolParam,
    #[id = "seq.group"]
    pub group: IntParam,
    #[id = "seq.rhythm"]
    pub rhythm: IntParam,
    #[id = "seq.tempo"]
    pub tempo: FloatParam,

    #[id = "master.level"]
    pub master: FloatParam,

    #[id = "pe78tonal[1].level"]
    pub lvl_bd: FloatParam,
    #[id = "pe78tonal[2].level"]
    pub lvl_cl: FloatParam,
    #[id = "pe78tonal[3].level"]
    pub lvl_lb: FloatParam,
    #[id = "pe78tonal[4].level"]
    pub lvl_cd: FloatParam,
    #[id = "pe78tonal[5].level"]
    pub lvl_hb: FloatParam,
    #[id = "pe78noise.level"]
    pub lvl_noise: FloatParam,

    #[id = "pe78tonal[1].vr4"]
    pub vr4_bd: FloatParam,
    #[id = "pe78tonal[2].vr4"]
    pub vr4_cl: FloatParam,
    #[id = "pe78tonal[3].vr4"]
    pub vr4_lb: FloatParam,
    #[id = "pe78tonal[4].vr4"]
    pub vr4_cd: FloatParam,
    #[id = "pe78tonal[5].vr4"]
    pub vr4_hb: FloatParam,
    #[id = "pe78noise.vr8"]
    pub vr8: FloatParam,
    #[id = "pe78noise.vr9"]
    pub vr9: FloatParam,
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
        let vr4 = |v: TonalVoice| t.vr4[v as usize];
        let group_names = names.clone();
        let group_parse = names.clone();
        let group_callback = names.clone();
        let rhythm_names = names.clone();
        let rhythm_parse = names;
        Self {
            seq_on: BoolParam::new("Sequencer", false),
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
            master: level("Master"),
            lvl_bd: level("BD level"),
            lvl_cl: level("CL level"),
            lvl_lb: level("LB level"),
            lvl_cd: level("CD level"),
            lvl_hb: level("HB level"),
            lvl_noise: level("Noise level"),
            vr4_bd: trimmer("BD decay (VR4)", vr4(TonalVoice::Bd)),
            vr4_cl: trimmer("CL decay (VR4)", vr4(TonalVoice::Cl)),
            vr4_lb: trimmer("LB decay (VR4)", vr4(TonalVoice::Lb)),
            vr4_cd: trimmer("CD decay (VR4)", vr4(TonalVoice::Cd)),
            vr4_hb: trimmer("HB decay (VR4)", vr4(TonalVoice::Hb)),
            vr8: trimmer("Noise level (VR8)", t.vr8),
            vr9: trimmer("Snare/cymbals balance (VR9)", t.vr9),
        }
    }
}

impl DrumsParams {
    /// Next smoothed value of every level (call once per sample, on the
    /// audio thread).
    #[inline]
    pub fn next_levels(&self) -> Levels {
        Levels {
            stems: [
                self.lvl_bd.smoothed.next(),
                self.lvl_cl.smoothed.next(),
                self.lvl_lb.smoothed.next(),
                self.lvl_cd.smoothed.next(),
                self.lvl_hb.smoothed.next(),
                self.lvl_noise.smoothed.next(),
            ],
            master: self.master.smoothed.next(),
        }
    }

    /// Current trimmer positions (call once per block).
    pub fn trimmer_positions(&self) -> TrimmerPositions {
        TrimmerPositions {
            vr4: [
                self.vr4_bd.value(),
                self.vr4_cl.value(),
                self.vr4_lb.value(),
                self.vr4_cd.value(),
                self.vr4_hb.value(),
            ],
            vr8: self.vr8.value(),
            vr9: self.vr9.value(),
        }
    }
}

/// A level: linear gain, shown and typed in dB, 0 dB by default.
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
    .with_unit(" dB")
    .with_value_to_string(Arc::new(|g| {
        if g <= MUTE_GAIN {
            String::from("-inf")
        } else {
            // Rounded first, + 0.0 turns -0.0 into 0.0: "-0.0" would not
            // read back to the same text.
            let db = (util::gain_to_db(g) * 10.0).round() / 10.0 + 0.0;
            format!("{db:.1}")
        }
    }))
    .with_string_to_value(formatters::s2v_f32_gain_to_db())
}

/// A trimmer: wiper position 0 to 1, not automatable, no smoothing.
fn trimmer(name: &str, default: f32) -> FloatParam {
    FloatParam::new(name, default, FloatRange::Linear { min: 0.0, max: 1.0 }).non_automatable()
}
