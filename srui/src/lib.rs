// srui - common UI for nice-plug plugins
// Copyright (c) 2026 Simone Pandolfi
//
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Common UI for nice-plug plugins: a pre-study of the library shared by
//! DIY 1978 Drums and srsynth (plan 02, D25-A).
//!
//! Everything tied to egui lives under [`egui`] (02/D27-A), so that the
//! framework-independent part that srsynth's own `srui` keeps under `ui::`
//! can later join this crate without clashing paths.
//!
//! The crate knows nothing of a particular plugin: widgets are written against
//! nice-plug's [`Param`](nice_plug::params::Param) and
//! [`ParamSetter`](nice_plug::prelude::ParamSetter) only (02/D3bis-A).

pub mod egui;
