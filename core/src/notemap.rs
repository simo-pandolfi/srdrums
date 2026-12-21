// srdrums - DIY 1978 Drums
// Copyright (c) 2026 Simone Pandolfi
//
// SPDX-License-Identifier: MIT OR Apache-2.0

//! MIDI note map (02/D13-A, 02/D14): which instrument each note plays.
//!
//! The default map is [`DEFAULT_TOML`] (`core/note_map.toml`, built in). An
//! optional override, in the same format, redefines single instruments: an
//! instrument written in the override replaces all its default notes, and
//! the notes of the override are taken away from the instruments that had
//! them in the default map (02/D14.1-a). One section per machine; this
//! version knows only `pe78`. No nice-plug and no file access here: the
//! container reads the override file and passes its text.

use std::fmt;

use sr1978drums::machine::Trigger;

/// The default map, built in.
pub const DEFAULT_TOML: &str = include_str!("../note_map.toml");

/// Machine of sr1978drums 0.1.0 (Practical Electronics 1978).
pub const MACHINE_PE78: &str = "pe78";

/// Instruments of `pe78`: stable names (map files) and trigger lines.
pub const PE78_INSTRUMENTS: [(&str, Trigger); 9] = [
    ("bd", Trigger::Bd),
    ("sd", Trigger::Sd),
    ("hb", Trigger::Hb),
    ("lb", Trigger::Lb),
    ("cd", Trigger::Cd),
    ("lc", Trigger::Lc),
    ("sc", Trigger::Sc),
    ("mr", Trigger::Mr),
    ("cl", Trigger::Cl),
];

/// Error in a map file: the whole file is rejected.
#[derive(Debug, Clone, PartialEq)]
pub struct MapError(pub String);

impl fmt::Display for MapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for MapError {}

/// Notes of each `pe78` instrument, [`PE78_INSTRUMENTS`] order.
type Notes = [Vec<u8>; 9];

/// Trigger line of each MIDI note.
#[derive(Debug, Clone, PartialEq)]
pub struct NoteMap {
    table: [Option<Trigger>; 128],
}

impl NoteMap {
    /// No note mapped.
    pub fn empty() -> Self {
        Self { table: [None; 128] }
    }

    /// The default map.
    pub fn defaults() -> Result<Self, MapError> {
        Ok(Self::from_notes(&parse_defaults()?))
    }

    /// The default map with an override. Returns the map and what the
    /// override took away from the default map, one line per instrument.
    pub fn with_override(text: &str) -> Result<(Self, Vec<String>), MapError> {
        let mut notes = parse_defaults()?;
        let mut notices = Vec::new();
        let over = parse(text, "override", &mut notices)?;
        let claimed: Vec<u8> = over.iter().flatten().flatten().copied().collect();
        for (k, (name, _)) in PE78_INSTRUMENTS.iter().enumerate() {
            if let Some(list) = &over[k] {
                notes[k] = list.clone();
            } else {
                let before = notes[k].clone();
                notes[k].retain(|n| !claimed.contains(n));
                let taken: Vec<u8> = before.into_iter().filter(|n| claimed.contains(n)).collect();
                if !taken.is_empty() {
                    notices.push(format!(
                        "{MACHINE_PE78}.{name}: notes {taken:?} taken by the override"
                    ));
                }
            }
        }
        Ok((Self::from_notes(&notes), notices))
    }

    /// Trigger line of a MIDI note, if the note is mapped.
    #[inline]
    pub fn trigger(&self, note: u8) -> Option<Trigger> {
        self.table.get(note as usize).copied().flatten()
    }

    fn from_notes(notes: &Notes) -> Self {
        let mut table = [None; 128];
        for (k, list) in notes.iter().enumerate() {
            for &n in list {
                table[n as usize] = Some(PE78_INSTRUMENTS[k].1);
            }
        }
        Self { table }
    }
}

/// Notes of the default map; every instrument present.
fn parse_defaults() -> Result<Notes, MapError> {
    let mut notices = Vec::new();
    let parsed = parse(DEFAULT_TOML, "default map", &mut notices)?;
    let mut notes: Notes = Default::default();
    for (k, list) in parsed.into_iter().enumerate() {
        notes[k] = list.ok_or_else(|| {
            MapError(format!(
                "default map: {MACHINE_PE78}.{} missing",
                PE78_INSTRUMENTS[k].0
            ))
        })?;
    }
    Ok(notes)
}

/// Instruments written in a map file (`None` if absent), checked: known
/// names, integer notes 0–127, no note on two instruments. Unknown machine
/// sections go to `notices`.
fn parse(
    text: &str,
    what: &str,
    notices: &mut Vec<String>,
) -> Result<[Option<Vec<u8>>; 9], MapError> {
    let doc: toml::Table = text
        .parse()
        .map_err(|e: toml::de::Error| MapError(format!("{what}: {}", e.message())))?;
    let mut out: [Option<Vec<u8>>; 9] = Default::default();
    for (machine, section) in &doc {
        if machine != MACHINE_PE78 {
            notices.push(format!(
                "{what}: machine [{machine}] unknown to this version, ignored"
            ));
            continue;
        }
        let section = section
            .as_table()
            .ok_or_else(|| MapError(format!("{what}: [{machine}] is not a section")))?;
        for (name, value) in section {
            let k = PE78_INSTRUMENTS
                .iter()
                .position(|(n, _)| n == name)
                .ok_or_else(|| MapError(format!("{what}: {machine}.{name}: unknown instrument")))?;
            let array = value.as_array().ok_or_else(|| {
                MapError(format!("{what}: {machine}.{name}: not a list of notes"))
            })?;
            let mut list = Vec::with_capacity(array.len());
            for v in array {
                let n = v
                    .as_integer()
                    .filter(|n| (0..=127).contains(n))
                    .ok_or_else(|| {
                        MapError(format!("{what}: {machine}.{name}: {v} is not a note 0–127"))
                    })?;
                let n = n as u8;
                if !list.contains(&n) {
                    list.push(n);
                }
            }
            out[k] = Some(list);
        }
    }
    let mut owner = [None::<usize>; 128];
    for (k, list) in out.iter().enumerate() {
        for &n in list.iter().flatten() {
            if let Some(j) = owner[n as usize] {
                return Err(MapError(format!(
                    "{what}: note {n} on both {MACHINE_PE78}.{} and {MACHINE_PE78}.{}",
                    PE78_INSTRUMENTS[j].0, PE78_INSTRUMENTS[k].0
                )));
            }
            owner[n as usize] = Some(k);
        }
    }
    Ok(out)
}
