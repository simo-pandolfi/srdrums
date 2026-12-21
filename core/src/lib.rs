// srdrums - DIY 1978 Drums
// Copyright (c) 2026 Simone Pandolfi
//
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The part of DIY 1978 Drums that does not depend on the container (plugin,
//! standalone, a future TUI, tests): the parameters and the engine.
//!
//! * [`params`]: the single definition of the parameters (02/D3bis-A). Every
//!   container holds one `Arc` of it and writes it through its own
//!   `GuiContext`; the engine reads it.
//! * [`engine`]: drives [`sr1978drums::machine::Machine`] and mixes it.
//! * [`notemap`]: MIDI note map, built-in defaults and optional override.
//! * [`rhythms`]: rhythm groups, built in and from override files.
//! * [`sequencer`]: plays a rhythm on the DAW's transport or on its own.
//! * [`triggers`]: gates of half a 16th note.
//!
//! `engine`, `notemap`, `rhythms`, `sequencer` and `triggers` do not use
//! nice-plug, so that they can be tested and reused on their own.
//!
//! This crate depends on `nice-plug` without default features: no plugin
//! format, window or audio device.

pub mod engine;
pub mod notemap;
pub mod params;
pub mod rhythms;
pub mod sequencer;
pub mod triggers;
