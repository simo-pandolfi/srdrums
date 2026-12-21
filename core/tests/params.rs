// srdrums - DIY 1978 Drums
// Copyright (c) 2026 Simone Pandolfi
//
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Parameters without a host: stable ids in the convention of srparams,
//! defaults, flags, formatting, and values written through a `GuiContext` of
//! our own (02/D3bis-A), also by key (03/D27-C, D28).

use std::sync::Arc;

use nice_plug::context::gui::{GuiContext, GuiContextInner};
use nice_plug::prelude::*;
use sr1978drums::machine::TonalVoice;
use srdrums_core::engine::{Levels, TrimmerPositions};
use srdrums_core::params::{DrumsParams, Pe78Tonal, TONAL_NAMES};
use srparams::convention::check_ids;
use srparams::nice::NiceParamTable;
use srparams::{ParamKey, ParamWriter};

/// The ids, in the order of `param_map()` (modules, then parameters, in field
/// order). Changing one breaks the saved projects. Convention of srparams
/// (03/D27-C, D28); generated from `DrumsParams` (03/D35-A).
const IDS: [&str; 18] = [
    "seq.on",
    "seq.group",
    "seq.rhythm",
    "seq.tempo",
    "master.level",
    "pe78tonal[1].level",
    "pe78tonal[1].vr4",
    "pe78tonal[2].level",
    "pe78tonal[2].vr4",
    "pe78tonal[3].level",
    "pe78tonal[3].vr4",
    "pe78tonal[4].level",
    "pe78tonal[4].vr4",
    "pe78tonal[5].level",
    "pe78tonal[5].vr4",
    "pe78noise.level",
    "pe78noise.vr8",
    "pe78noise.vr9",
];

#[test]
fn ids_are_stable() {
    let params = DrumsParams::default();
    let ids: Vec<String> = params
        .param_map()
        .into_iter()
        .map(|(id, _, _)| id)
        .collect();
    assert_eq!(ids, IDS);
}

/// The ids follow the convention, without duplicates or 31-bit hash
/// collisions (03/D27-C).
#[test]
fn ids_follow_the_convention() {
    let ids: Vec<String> = DrumsParams::default()
        .param_map()
        .into_iter()
        .map(|(id, _, _)| id)
        .collect();
    let problems = check_ids(ids.iter().map(String::as_str));
    assert!(problems.is_empty(), "{problems:?}");
}

/// `pe78tonal[i]` is the tonal voice at position `i - 1` of the engine, in the
/// order of `TonalVoice` (03/D28): writing a module's parameters by key moves
/// that voice's level and trimmer, and no other.
#[test]
fn tonal_modules_are_the_engine_voices() {
    for (n, voice) in TonalVoice::ALL.into_iter().enumerate() {
        let position = voice as usize;
        let params = Arc::new(DrumsParams::default());
        let table = NiceParamTable::new(params.clone()).unwrap();
        let ctx = own_context();
        let setter = ctx.param_setter();
        let access = table.access(&setter);
        let index = n as u8 + 1;

        let module = DrumsParams::PE78TONAL.at(index);
        let vr4 = module.param(Pe78Tonal::VR4).to_key();
        assert_eq!(vr4.array_position(), Some(position));
        access.set_once(table.get(&vr4).unwrap(), 0.25);
        let mut expected = TrimmerPositions::default();
        expected.vr4[position] = 0.25;
        assert_eq!(params.trimmer_positions(), expected, "{vr4}");

        let level = module.param(Pe78Tonal::LEVEL).to_key();
        access.set_once(table.get(&level).unwrap(), 0.0);
        for (_, ptr, _) in params.param_map() {
            unsafe { ptr._internal_update_smoother(48_000.0, true) };
        }
        let stems = params.next_levels().stems;
        for (i, gain) in stems.into_iter().enumerate() {
            assert_eq!(gain == 1.0, i != position, "{level}: {stems:?}");
        }
    }
}

/// One host group per module, the tonal voices named as in `TONAL_NAMES`.
#[test]
fn groups_are_the_modules() {
    for (id, _, group) in DrumsParams::default().param_map() {
        let key = ParamKey::parse(&id).unwrap();
        let expected = match key.module() {
            "seq" => "Sequencer",
            "master" => "Master",
            "pe78tonal" => TONAL_NAMES[key.array_position().unwrap()],
            "pe78noise" => "Noise",
            m => panic!("module {m}"),
        };
        assert_eq!(group, expected, "{id}");
    }
}

#[test]
fn levels_and_sequencer_are_automatable_trimmers_and_tempo_are_not() {
    let params = DrumsParams::default();
    for (id, ptr, _) in params.param_map() {
        let flags = unsafe { ptr.flags() };
        let automatable = !flags.contains(ParamFlags::NON_AUTOMATABLE);
        let expect =
            id.ends_with(".level") || ["seq.on", "seq.group", "seq.rhythm"].contains(&id.as_str());
        assert_eq!(automatable, expect, "{id}");
        // Only the tempo is hidden from the host (02/D20-A).
        assert_eq!(
            flags.contains(ParamFlags::HIDDEN),
            id == "seq.tempo",
            "{id}"
        );
    }
}

#[test]
fn group_and_rhythm_show_names() {
    let params = DrumsParams::default();
    assert!(!params.seq.on.value());
    assert_eq!(params.seq.tempo.value(), 100.0);
    assert_eq!(params.seq.group.to_string(), "Vintage");
    assert_eq!(params.seq.rhythm.to_string(), "Waltz");
    assert_eq!(
        params
            .seq
            .group
            .normalized_value_to_string(1.0 / 15.0, false),
        "Classic"
    );
    assert_eq!(params.seq.group.normalized_value_to_string(1.0, false), "—");
    assert_eq!(
        params
            .seq
            .rhythm
            .normalized_value_to_string(14.0 / 31.0, false),
        "Bossa Nova"
    );
    assert_eq!(
        params
            .seq
            .rhythm
            .normalized_value_to_string(15.0 / 31.0, false),
        "—"
    );

    // The rhythm's text follows the group parameter.
    let ctx = own_context();
    let setter = ctx.param_setter();
    setter.set_parameter(&params.seq.group, 3);
    assert_eq!(params.seq.group.to_string(), "Test");
    assert_eq!(params.seq.rhythm.to_string(), "Test bd");
}

#[test]
fn defaults() {
    let params = DrumsParams::default();
    assert_eq!(params.trimmer_positions(), TrimmerPositions::default());
    let t = TrimmerPositions::default();
    assert!((t.vr4[0] - 148e3 / 470e3).abs() < 1e-6, "{}", t.vr4[0]);
    assert!((t.vr8 - 0.9).abs() < 1e-6, "{}", t.vr8);
    assert!((t.vr9 - 34.0 / 220.0).abs() < 1e-6, "{}", t.vr9);
    for p in [
        &params.master.level,
        &params.pe78tonal[0].level,
        &params.pe78noise.level,
    ] {
        assert_eq!(p.value(), 1.0);
        assert_eq!(p.to_string(), "0.0 dB");
    }
}

#[test]
fn level_text() {
    let params = DrumsParams::default();
    let p = &params.pe78tonal[0].level;
    assert_eq!(p.normalized_value_to_string(0.0, true), "Off");
    assert_eq!(p.normalized_value_to_string(0.0, false), "Off");
    let top = p.normalized_value_to_string(1.0, true);
    assert_eq!(top, "12.0 dB");
    let n = p.string_to_normalized_value("-6").unwrap();
    let g = p.preview_plain(n);
    assert!((util::gain_to_db(g) + 6.0).abs() < 1e-3, "{g}");
    assert_eq!(p.string_to_normalized_value("-inf"), Some(0.0));
    assert_eq!(p.string_to_normalized_value("Off"), Some(0.0));
    assert_eq!(p.string_to_normalized_value("-6.0 dB"), Some(n));
}

/// Value → text → value → text gives the same text, for every parameter
/// and 1001 normalized values (clap-validator `param-conversions`).
#[test]
fn text_reads_back_to_the_same_text() {
    let params = DrumsParams::default();
    for (id, ptr, _) in params.param_map() {
        for i in 0..=1000 {
            let x = i as f32 / 1000.0;
            let a = unsafe { ptr.normalized_value_to_string(x, false) };
            let y = unsafe { ptr.string_to_normalized_value(&a) }
                .unwrap_or_else(|| panic!("{id}: {a:?} does not read back"));
            let b = unsafe { ptr.normalized_value_to_string(y, false) };
            assert_eq!(a, b, "{id}: {x} -> {a:?} -> {y} -> {b:?}");
        }
    }
}

/// A `GuiContext` of our own, as a TUI or a test container has (nice-plug
/// 0.4: the container implements `GuiContextInner`, and `GuiContext` wraps it).
struct OwnContext;
impl GuiContextInner for OwnContext {
    fn plugin_api(&self) -> PluginApi {
        PluginApi::Standalone
    }
    unsafe fn raw_begin_set_parameter(&self, _p: ParamPtr) {}
    unsafe fn raw_set_parameter_normalized(&self, p: ParamPtr, v: f32) {
        unsafe {
            p._internal_set_normalized_value(v);
        }
    }
    unsafe fn raw_end_set_parameter(&self, _p: ParamPtr) {}
    fn get_state(&self) -> PluginState {
        unimplemented!()
    }
    fn set_state(&self, _s: PluginState) {}
    fn request_restart(&self) {}
}

fn own_context() -> GuiContext {
    GuiContext::new(Arc::new(OwnContext))
}

#[test]
fn values_written_through_a_gui_context_reach_the_engine_side() {
    let params = DrumsParams::default();
    let ctx = own_context();
    let setter = ctx.param_setter();
    setter.begin_set_parameter(&params.pe78tonal[0].vr4);
    setter.set_parameter(&params.pe78tonal[0].vr4, 0.25);
    setter.end_set_parameter(&params.pe78tonal[0].vr4);
    assert_eq!(params.trimmer_positions().vr4[0], 0.25);

    // Levels: the smoother goes to the new value in 20 ms.
    let fs = 48_000.0;
    for (_, ptr, _) in params.param_map() {
        unsafe { ptr._internal_update_smoother(fs, true) };
    }
    assert_eq!(params.next_levels(), Levels::UNITY);
    setter.set_parameter(&params.master.level, 0.5);
    for (_, ptr, _) in params.param_map() {
        unsafe { ptr._internal_update_smoother(fs, false) };
    }
    let mut last = Levels::UNITY;
    for _ in 0..(fs as usize / 50) {
        last = params.next_levels();
    }
    assert!((last.master - 0.5).abs() < 1e-4, "{}", last.master);
    assert_eq!(last.stems, [1.0; 6]);
}
