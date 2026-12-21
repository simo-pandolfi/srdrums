// srdrums - DIY 1978 Drums
// Copyright (c) 2026 Simone Pandolfi
//
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Rhythm library (02/D17-A): groups of rhythms, built in and from the user's
//! override files.
//!
//! A file holds one group:
//!
//! ```toml
//! group = "Vintage"
//! machine = "pe78"
//!
//! [[rhythm]]
//! name = "Bossa Nova"
//! steps = 32
//! bd = "x.....x.x.....x.x.....x.x.....x."
//! ```
//!
//! One character per step (a 16th note): `x` or `X` = hit, `.` or `-` = rest;
//! spaces and `|` are ignored. An instrument without a line is silent.
//!
//! Override files (same format) are merged into the built-in groups
//! (02/D17-A): a group with the name of an existing group changes only what
//! it writes; in an existing rhythm each line written replaces that line
//! (`""` silences the instrument) and `steps`, if written, must not change; a
//! new rhythm (with `steps`) is added at the end of its group; a new group is
//! added after the others. A file with an error is rejected as a whole, with
//! a notice; the other files still apply. Groups of an unknown machine are
//! ignored with a notice. No nice-plug and no file access here.

use std::fmt;

use sr1978drums::machine::Gates;

use crate::notemap::{MACHINE_PE78, PE78_INSTRUMENTS};

/// Most groups: the range of the `group` parameter (02/D18-A).
pub const MAX_GROUPS: usize = 32;
/// Most rhythms in a group: the range of the `rhythm` parameter (02/D18-A).
pub const MAX_RHYTHMS: usize = 64;

/// Built-in groups, in the order shown to the user: file name and text.
pub const BUILT_IN: [(&str, &str); 4] = [
    ("vintage.toml", include_str!("../rhythms/vintage.toml")),
    ("classic.toml", include_str!("../rhythms/classic.toml")),
    ("hard.toml", include_str!("../rhythms/hard.toml")),
    ("test.toml", include_str!("../rhythms/test.toml")),
];

/// Error in a rhythm file: the whole file is rejected.
#[derive(Debug, Clone, PartialEq)]
pub struct RhythmError(pub String);

impl fmt::Display for RhythmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for RhythmError {}

/// One rhythm: the trigger lines hit at each step.
#[derive(Debug, Clone, PartialEq)]
pub struct Rhythm {
    pub name: String,
    pub steps: Vec<Gates>,
}

/// A named group of rhythms for one machine.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub name: String,
    pub machine: String,
    pub rhythms: Vec<Rhythm>,
}

/// All the groups, in the order of the `group` parameter.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Library {
    pub groups: Vec<Group>,
}

/// A rhythm as written in a file: `steps` and lines are optional in an
/// override.
struct FileRhythm {
    name: String,
    steps: Option<usize>,
    /// Instrument index ([`PE78_INSTRUMENTS`]) and its hits.
    lines: Vec<(usize, Vec<bool>)>,
}

/// A group as written in a file.
struct FileGroup {
    name: String,
    machine: String,
    rhythms: Vec<FileRhythm>,
}

impl Library {
    /// The built-in groups.
    pub fn built_in() -> Result<Self, RhythmError> {
        let mut lib = Library::default();
        for (file, text) in BUILT_IN {
            let g = parse(text).map_err(|e| RhythmError(format!("{file}: {e}")))?;
            if g.machine != MACHINE_PE78 {
                return Err(RhythmError(format!(
                    "{file}: machine {} unknown",
                    g.machine
                )));
            }
            lib.add_group(g)
                .map_err(|e| RhythmError(format!("{file}: {e}")))?;
        }
        Ok(lib)
    }

    /// The built-in groups merged with the override files, in the given
    /// order (file name, text). Returns the library and the notices: files
    /// rejected, groups ignored.
    pub fn with_overrides(files: &[(String, String)]) -> Result<(Self, Vec<String>), RhythmError> {
        let mut lib = Self::built_in()?;
        let mut notices = Vec::new();
        for (file, text) in files {
            let g = match parse(text) {
                Ok(g) => g,
                Err(e) => {
                    notices.push(format!("{file} rejected: {e}"));
                    continue;
                }
            };
            if g.machine != MACHINE_PE78 {
                notices.push(format!(
                    "{file}: machine {} unknown to this version, ignored",
                    g.machine
                ));
                continue;
            }
            // Apply to a copy: a file with an error changes nothing.
            let mut next = lib.clone();
            match next.merge(g) {
                Ok(()) => lib = next,
                Err(e) => notices.push(format!("{file} rejected: {e}")),
            }
        }
        Ok((lib, notices))
    }

    /// The rhythm at `group`, `rhythm`, if both exist.
    #[inline]
    pub fn rhythm(&self, group: usize, rhythm: usize) -> Option<&Rhythm> {
        self.groups.get(group)?.rhythms.get(rhythm)
    }

    /// Group and rhythm names, for the parameters' text.
    pub fn names(&self) -> Vec<(String, Vec<String>)> {
        self.groups
            .iter()
            .map(|g| {
                (
                    g.name.clone(),
                    g.rhythms.iter().map(|r| r.name.clone()).collect(),
                )
            })
            .collect()
    }

    /// A new, complete group.
    fn add_group(&mut self, g: FileGroup) -> Result<(), String> {
        if self.groups.iter().any(|x| x.name == g.name) {
            return Err(format!("group {} defined twice", g.name));
        }
        if self.groups.len() >= MAX_GROUPS {
            return Err(format!("more than {MAX_GROUPS} groups"));
        }
        let mut group = Group {
            name: g.name,
            machine: g.machine,
            rhythms: Vec::new(),
        };
        for r in g.rhythms {
            group.add_rhythm(r)?;
        }
        self.groups.push(group);
        Ok(())
    }

    /// An override group: merged into the group with its name, or added.
    fn merge(&mut self, g: FileGroup) -> Result<(), String> {
        let Some(group) = self.groups.iter_mut().find(|x| x.name == g.name) else {
            return self.add_group(g);
        };
        if group.machine != g.machine {
            return Err(format!(
                "group {} is for machine {}",
                group.name, group.machine
            ));
        }
        for r in g.rhythms {
            match group.rhythms.iter_mut().find(|x| x.name == r.name) {
                Some(existing) => {
                    let n = existing.steps.len();
                    if let Some(s) = r.steps.filter(|&s| s != n) {
                        return Err(format!(
                            "{}: steps {s} instead of {n} (a rhythm of another length needs a new name)",
                            r.name
                        ));
                    }
                    for (k, hits) in r.lines {
                        check_length(&r.name, k, &hits, n)?;
                        for (step, gates) in existing.steps.iter_mut().enumerate() {
                            gates[PE78_INSTRUMENTS[k].1 as usize] =
                                hits.get(step).copied().unwrap_or(false);
                        }
                    }
                }
                None => group.add_rhythm(r)?,
            }
        }
        Ok(())
    }
}

impl Group {
    /// A new, complete rhythm at the end.
    fn add_rhythm(&mut self, r: FileRhythm) -> Result<(), String> {
        let n = r
            .steps
            .ok_or_else(|| format!("{}: new rhythm without steps", r.name))?;
        if self.rhythms.len() >= MAX_RHYTHMS {
            return Err(format!(
                "group {}: more than {MAX_RHYTHMS} rhythms",
                self.name
            ));
        }
        let mut steps = vec![[false; 9]; n];
        for (k, hits) in r.lines {
            check_length(&r.name, k, &hits, n)?;
            for (step, gates) in steps.iter_mut().enumerate() {
                gates[PE78_INSTRUMENTS[k].1 as usize] = hits.get(step).copied().unwrap_or(false);
            }
        }
        self.rhythms.push(Rhythm {
            name: r.name,
            steps,
        });
        Ok(())
    }
}

/// A line must have one character per step; `""` (no hits) is accepted.
fn check_length(rhythm: &str, k: usize, hits: &[bool], n: usize) -> Result<(), String> {
    if !hits.is_empty() && hits.len() != n {
        return Err(format!(
            "{rhythm}.{}: {} steps instead of {n}",
            PE78_INSTRUMENTS[k].0,
            hits.len()
        ));
    }
    Ok(())
}

/// One group file.
fn parse(text: &str) -> Result<FileGroup, String> {
    let doc: toml::Table = text
        .parse()
        .map_err(|e: toml::de::Error| e.message().to_string())?;
    let string = |key: &str| -> Result<String, String> {
        doc.get(key)
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string)
            .ok_or_else(|| format!("no \"{key}\""))
    };
    let name = string("group")?;
    let machine = string("machine")?;
    for key in doc.keys() {
        if !["group", "machine", "rhythm"].contains(&key.as_str()) {
            return Err(format!("unknown key \"{key}\""));
        }
    }
    let mut rhythms: Vec<FileRhythm> = Vec::new();
    let empty = Vec::new();
    let list = match doc.get("rhythm") {
        None => &empty,
        Some(v) => v.as_array().ok_or("\"rhythm\" must be [[rhythm]] tables")?,
    };
    for item in list {
        let t = item
            .as_table()
            .ok_or("\"rhythm\" must be [[rhythm]] tables")?;
        let rname = t
            .get("name")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .ok_or("rhythm without a name")?
            .to_string();
        if rhythms.iter().any(|r| r.name == rname) {
            return Err(format!("{rname}: defined twice"));
        }
        let mut steps = None;
        let mut lines = Vec::new();
        for (key, value) in t {
            match key.as_str() {
                "name" => {}
                "steps" => {
                    let n = value
                        .as_integer()
                        .filter(|&n| (1..=256).contains(&n))
                        .ok_or_else(|| format!("{rname}: steps must be 1–256"))?;
                    steps = Some(n as usize);
                }
                inst => {
                    let k = PE78_INSTRUMENTS
                        .iter()
                        .position(|(n, _)| *n == inst)
                        .ok_or_else(|| format!("{rname}: unknown instrument \"{inst}\""))?;
                    let s = value
                        .as_str()
                        .ok_or_else(|| format!("{rname}.{inst}: not a string"))?;
                    lines.push((k, hits(s).map_err(|e| format!("{rname}.{inst}: {e}"))?));
                }
            }
        }
        rhythms.push(FileRhythm {
            name: rname,
            steps,
            lines,
        });
    }
    Ok(FileGroup {
        name,
        machine,
        rhythms,
    })
}

/// The hits of a line.
fn hits(s: &str) -> Result<Vec<bool>, String> {
    s.chars()
        .filter(|c| *c != ' ' && *c != '|')
        .map(|c| match c {
            'x' | 'X' => Ok(true),
            '.' | '-' => Ok(false),
            _ => Err(format!("character '{c}' (use x and .)")),
        })
        .collect()
}
