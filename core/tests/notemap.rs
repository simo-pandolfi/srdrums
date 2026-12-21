// srdrums - DIY 1978 Drums
// Copyright (c) 2026 Simone Pandolfi
//
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Note map: built-in defaults, partial override (02/D14, 02/D14.1-a).

use std::collections::HashSet;

use sr1978drums::machine::Trigger;
use srdrums_core::notemap::{NoteMap, PE78_INSTRUMENTS};

/// The General MIDI map of 02/D13-A.
const GM: [(u8, Trigger); 15] = [
    (36, Trigger::Bd),
    (35, Trigger::Bd),
    (38, Trigger::Sd),
    (40, Trigger::Sd),
    (60, Trigger::Hb),
    (61, Trigger::Lb),
    (64, Trigger::Cd),
    (62, Trigger::Cd),
    (63, Trigger::Cd),
    (46, Trigger::Lc),
    (49, Trigger::Lc),
    (42, Trigger::Sc),
    (44, Trigger::Sc),
    (70, Trigger::Mr),
    (75, Trigger::Cl),
];

fn assert_map(map: &NoteMap, expect: &[(u8, Trigger)]) {
    let mapped: HashSet<u8> = expect.iter().map(|&(n, _)| n).collect();
    for &(n, t) in expect {
        assert_eq!(map.trigger(n), Some(t), "note {n}");
    }
    for n in 0..=127u8 {
        if !mapped.contains(&n) {
            assert_eq!(map.trigger(n), None, "note {n}");
        }
    }
    assert_eq!(map.trigger(200), None);
}

#[test]
fn the_built_in_map_is_general_midi() {
    assert_map(&NoteMap::defaults().unwrap(), &GM);
}

#[test]
fn instrument_names_cover_every_line_once() {
    let lines: HashSet<Trigger> = PE78_INSTRUMENTS.iter().map(|&(_, t)| t).collect();
    assert_eq!(lines, Trigger::ALL.into_iter().collect());
    let names: HashSet<&str> = PE78_INSTRUMENTS.iter().map(|&(n, _)| n).collect();
    assert_eq!(names.len(), 9);
}

#[test]
fn an_empty_override_changes_nothing() {
    for text in ["", "# nothing\n", "[pe78]\n"] {
        let (map, notices) = NoteMap::with_override(text).unwrap();
        assert_map(&map, &GM);
        assert!(notices.is_empty(), "{notices:?}");
    }
}

#[test]
fn an_instrument_in_the_override_replaces_all_its_notes() {
    let (map, notices) = NoteMap::with_override("[pe78]\nlc = [49]\nmr = []\n").unwrap();
    let expect: Vec<(u8, Trigger)> = GM
        .iter()
        .copied()
        .filter(|&(n, _)| n != 46 && n != 70)
        .collect();
    assert_map(&map, &expect);
    assert!(notices.is_empty(), "{notices:?}");
}

#[test]
fn override_notes_are_taken_from_the_default_owners() {
    // The example file: sc on 40 takes 40 from sd's defaults; sd and lc
    // rewritten too.
    let text = include_str!("../../note_map.example.toml");
    let (map, notices) = NoteMap::with_override(text).unwrap();
    assert_eq!(map.trigger(40), Some(Trigger::Sc));
    assert_eq!(map.trigger(38), Some(Trigger::Sd));
    assert_eq!(map.trigger(42), None);
    assert_eq!(map.trigger(44), None);
    assert_eq!(map.trigger(46), None);
    assert_eq!(map.trigger(49), Some(Trigger::Lc));
    assert!(notices.is_empty(), "sd was rewritten: {notices:?}");

    // sd not rewritten: 40 is taken from it, and the log says so.
    let (map, notices) = NoteMap::with_override("[pe78]\nsc = [40]\n").unwrap();
    assert_eq!(map.trigger(40), Some(Trigger::Sc));
    assert_eq!(map.trigger(38), Some(Trigger::Sd));
    assert_eq!(notices, ["pe78.sd: notes [40] taken by the override"]);
}

#[test]
fn errors_reject_the_whole_override() {
    for (text, part) in [
        ("[pe78\n", "override"),
        ("[pe78]\nxx = [1]\n", "unknown instrument"),
        ("[pe78]\nbd = 36\n", "not a list"),
        ("[pe78]\nbd = [128]\n", "not a note"),
        ("[pe78]\nbd = [-1]\n", "not a note"),
        ("[pe78]\nbd = [\"36\"]\n", "not a note"),
        ("[pe78]\nbd = [50]\nsd = [50]\n", "note 50 on both"),
        ("pe78 = 1\n", "not a section"),
    ] {
        let e = NoteMap::with_override(text).unwrap_err();
        assert!(e.0.contains(part), "{text:?}: {e}");
    }
}

#[test]
fn unknown_machines_are_ignored_with_a_notice() {
    let (map, notices) = NoteMap::with_override("[tn131]\ncm = [56]\n").unwrap();
    assert_map(&map, &GM);
    assert_eq!(notices.len(), 1);
    assert!(notices[0].contains("[tn131]"), "{notices:?}");
}

#[test]
fn repeated_notes_in_one_instrument_are_kept_once() {
    let (map, _) = NoteMap::with_override("[pe78]\nbd = [36, 36, 35]\n").unwrap();
    assert_map(&map, &GM);
}
