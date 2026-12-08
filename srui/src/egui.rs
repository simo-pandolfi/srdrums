// srui - common UI for nice-plug plugins
// Copyright (c) 2026 Simone Pandolfi
//
// SPDX-License-Identifier: MIT OR Apache-2.0

//! egui widgets and theme.
//!
//! - [`color`]: Oklch helpers (`palette`).
//! - [`theme`]: light and dark themes, colors derived from one hue by a recipe.
//! - [`metrics`]: fixed sizes of the widgets.
//! - [`style`]: colors and sizes of each widget kind, built from a theme.
//! - [`slider`]: horizontal slider for any parameter.
//! - [`switch`]: two-state pill switch, for a parameter or a plain `bool`.
//!
//! Adapted from srsynth (`gui/`), with the host gestures fixed (02/D24-A):
//! every value a widget writes is inside a `begin_set_parameter` /
//! `end_set_parameter` pair.

pub mod color;
pub mod metrics;
pub mod slider;
pub mod style;
pub mod switch;
pub mod theme;
