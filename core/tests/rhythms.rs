// srdrums - DIY 1978 Drums
// Copyright (c) 2026 Simone Pandolfi
//
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Rhythm library: built-in groups, overrides (02/D17-A).

use sr1978drums::machine::Trigger;
use srdrums_core::rhythms::{Library, MAX_GROUPS, MAX_RHYTHMS};

fn line(lib: &Library, g: usize, r: usize, t: Trigger) -> String {
    lib.rhythm(g, r)
        .unwrap()
        .steps
        .iter()
        .map(|s| if s[t as usize] { 'x' } else { '.' })
        .collect()
}

fn files(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter()
        .map(|(n, t)| (n.to_string(), t.to_string()))
        .collect()
}

#[test]
fn built_in_groups() {
    let lib = Library::built_in().unwrap();
    let names: Vec<(&str, usize)> = lib
        .groups
        .iter()
        .map(|g| (g.name.as_str(), g.rhythms.len()))
        .collect();
    assert_eq!(
        names,
        [("Vintage", 15), ("Classic", 10), ("Hard", 7), ("Test", 8)]
    );
    assert!(lib.groups.iter().all(|g| g.machine == "pe78"));
    for g in &lib.groups {
        for r in &g.rhythms {
            assert!(
                [24, 32].contains(&r.steps.len()),
                "{}: {}",
                r.name,
                r.steps.len()
            );
        }
    }
    let vintage = &lib.groups[0];
    assert_eq!(vintage.rhythms[0].name, "Waltz");
    assert_eq!(vintage.rhythms[14].name, "Bossa Nova");
    // Bossa Nova as written in core/rhythms/vintage.toml.
    assert_eq!(
        line(&lib, 0, 14, Trigger::Bd),
        "x.....x.x.....x.x.....x.x.....x."
    );
    assert_eq!(
        line(&lib, 0, 14, Trigger::Cl),
        "x.....x.....x.......x.....x....."
    );
    assert_eq!(
        line(&lib, 0, 14, Trigger::Sc),
        "....x.x.....x.x.....x.x.....x.x."
    );
    assert_eq!(
        line(&lib, 0, 14, Trigger::Mr),
        "x.x.x.x.x.x.x.x.x.x.x.x.x.x.x.x."
    );
    assert_eq!(line(&lib, 0, 14, Trigger::Sd), ".".repeat(32));
    // Waltz: bass drum and long cymbal on the first step, snare on the 5th.
    assert_eq!(line(&lib, 0, 0, Trigger::Bd), "x...........x...........");
    assert_eq!(line(&lib, 0, 0, Trigger::Sd), "....x...x.....x.x...x...");
}

#[test]
fn no_overrides_is_the_built_in_library() {
    let (lib, notices) = Library::with_overrides(&[]).unwrap();
    assert_eq!(lib, Library::built_in().unwrap());
    assert!(notices.is_empty());
}

#[test]
fn an_override_line_replaces_one_instrument_of_one_rhythm() {
    let over = r#"
group = "Vintage"
machine = "pe78"

[[rhythm]]
name = "Bossa Nova"
bd = "x... x... x... x... x... x... x... x..."
mr = ""
"#;
    let (lib, notices) = Library::with_overrides(&files(&[("a.toml", over)])).unwrap();
    assert!(notices.is_empty(), "{notices:?}");
    assert_eq!(line(&lib, 0, 14, Trigger::Bd), "x...".repeat(8));
    assert_eq!(line(&lib, 0, 14, Trigger::Mr), ".".repeat(32));
    // Untouched lines and rhythms.
    assert_eq!(
        line(&lib, 0, 14, Trigger::Cl),
        "x.....x.....x.......x.....x....."
    );
    let built_in = Library::built_in().unwrap();
    assert_eq!(lib.groups[0].rhythms[13], built_in.groups[0].rhythms[13]);
    assert_eq!(lib.groups[1..], built_in.groups[1..]);
}

#[test]
fn new_rhythms_and_groups_are_added_at_the_end() {
    let over = r#"
group = "Latin"
machine = "pe78"

[[rhythm]]
name = "Son clave"
steps = 16
cl = "x..x..x...x.x..."
"#;
    let extra = r#"
group = "Test"
machine = "pe78"

[[rhythm]]
name = "Test cl"
steps = 16
cl = "x...x...x...x..."
"#;
    let (lib, notices) =
        Library::with_overrides(&files(&[("a.toml", over), ("b.toml", extra)])).unwrap();
    assert!(notices.is_empty(), "{notices:?}");
    assert_eq!(lib.groups.len(), 5);
    assert_eq!(lib.groups[4].name, "Latin");
    assert_eq!(line(&lib, 4, 0, Trigger::Cl), "x..x..x...x.x...");
    assert_eq!(lib.groups[3].rhythms.len(), 9);
    assert_eq!(lib.groups[3].rhythms[8].name, "Test cl");
}

#[test]
fn a_file_with_an_error_is_rejected_and_the_others_apply() {
    let good = "group = \"Vintage\"\nmachine = \"pe78\"\n[[rhythm]]\nname = \"Waltz\"\nsd = \"\"\n";
    let bad = [
        "group = \"Vintage\"\n", // no machine
        "group = \"Vintage\"\nmachine = \"pe78\"\n[[rhythm]]\nname = \"Waltz\"\nbd = \"x\"\n", // length
        "group = \"Vintage\"\nmachine = \"pe78\"\n[[rhythm]]\nname = \"Waltz\"\nsteps = 32\n", // steps change
        "group = \"Vintage\"\nmachine = \"pe78\"\n[[rhythm]]\nname = \"New\"\nbd = \"x...\"\n", // no steps
        "group = \"Vintage\"\nmachine = \"pe78\"\n[[rhythm]]\nname = \"Waltz\"\nzz = \"\"\n", // instrument
        "group = \"Vintage\"\nmachine = \"pe78\"\n[[rhythm]]\nname = \"Waltz\"\nbd = \"o\"\n", // character
        "group = \"Vintage\"\nmachine = \"pe78\"\nbpm = 120\n", // unknown key
        "group = \"X\"\nmachine = \"pe78\"\n[[rhythm]]\nname = \"A\"\nsteps = 4\n[[rhythm]]\nname = \"A\"\nsteps = 4\n",
        "not toml",
    ];
    for b in bad {
        let (lib, notices) =
            Library::with_overrides(&files(&[("bad.toml", b), ("good.toml", good)])).unwrap();
        assert_eq!(notices.len(), 1, "{b:?}: {notices:?}");
        assert!(notices[0].starts_with("bad.toml rejected"), "{notices:?}");
        assert_eq!(line(&lib, 0, 0, Trigger::Sd), ".".repeat(24), "{b:?}");
        assert_eq!(lib.groups.len(), 4, "{b:?}");
    }
}

#[test]
fn unknown_machines_are_ignored_with_a_notice() {
    let over = "group = \"TN131\"\nmachine = \"tn131\"\n";
    let (lib, notices) = Library::with_overrides(&files(&[("t.toml", over)])).unwrap();
    assert_eq!(lib, Library::built_in().unwrap());
    assert_eq!(notices.len(), 1);
    assert!(notices[0].contains("tn131"), "{notices:?}");
}

#[test]
fn limits() {
    assert_eq!((MAX_GROUPS, MAX_RHYTHMS), (16, 32));
    let mut text = String::from("group = \"Big\"\nmachine = \"pe78\"\n");
    for i in 0..=MAX_RHYTHMS {
        text.push_str(&format!("[[rhythm]]\nname = \"R{i}\"\nsteps = 1\n"));
    }
    let (lib, notices) = Library::with_overrides(&files(&[("big.toml", &text)])).unwrap();
    assert_eq!(lib.groups.len(), 4);
    assert!(notices[0].contains("more than 32"), "{notices:?}");
}

#[test]
fn the_example_override_applies() {
    let text = include_str!("../../rhythms.example.toml");
    let (lib, notices) =
        Library::with_overrides(&files(&[("rhythms.example.toml", text)])).unwrap();
    assert!(notices.is_empty(), "{notices:?}");
    assert_eq!(line(&lib, 0, 14, Trigger::Mr), ".".repeat(32));
    assert_eq!(
        line(&lib, 0, 14, Trigger::Cl),
        "x..x..x...x.x...x..x..x...x.x..."
    );
}
