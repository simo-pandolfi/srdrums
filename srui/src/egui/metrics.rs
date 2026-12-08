// srui - common UI for nice-plug plugins
// Copyright (c) 2026 Simone Pandolfi
//
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Fixed sizes of the widgets, in logical points.
//!
//! Values from srsynth `gui/slot_metrics.rs` and `gui/glow_coeff.rs`. Only the
//! widgets of this crate are here; the slot layout of srsynth (label columns
//! proportional to the slot width) is not.

/// Number of glow layers.
pub const N_GLOW_ALPHA_WEIGHTS: usize = 6;

/// Glow alpha per layer, innermost first (falloff ratio about 0.55 per layer).
pub const GLOW_ALPHA_WEIGHTS_6: [f32; N_GLOW_ALPHA_WEIGHTS] = [140.0, 77.0, 42.0, 23.0, 13.0, 7.0];

/// Drag sensitivity and glow, common to the sliders.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SliderMetrics {
    /// Normalized change per slider width of drag.
    pub drag_multiplier_normal: f32,
    /// The same with Shift held.
    pub drag_multiplier_fine: f32,
    /// The same with Ctrl (Command) held.
    pub drag_multiplier_coarse: f32,
    pub glow_alpha_weights: [f32; N_GLOW_ALPHA_WEIGHTS],
}

impl Default for SliderMetrics {
    fn default() -> Self {
        Self {
            drag_multiplier_normal: 1.0,
            drag_multiplier_fine: 0.25,
            drag_multiplier_coarse: 2.0,
            glow_alpha_weights: GLOW_ALPHA_WEIGHTS_6,
        }
    }
}

/// Horizontal slider.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HSliderMetrics {
    /// Total widget height.
    pub height: f32,
    pub track_height: f32,
    pub travel_rounding: u8,
    /// Rectangular handle width.
    pub handle_w: f32,
    /// Rectangular handle height.
    pub handle_h: f32,
    /// Value text font size (drawn on the track).
    pub value_font_size: f32,
    pub glow_radius_step: f32,
    pub handle_rounding: f32,
    pub handle_glow_radius_step: f32,
    pub handle_shadow_offset_y: f32,
    pub handle_shadow_expand: f32,
}

impl Default for HSliderMetrics {
    fn default() -> Self {
        Self {
            height: 20.0,
            track_height: 9.0,
            travel_rounding: 5,
            handle_w: 6.0,
            handle_h: 17.0,
            value_font_size: 8.0,
            glow_radius_step: 0.8,
            handle_rounding: 2.0,
            handle_glow_radius_step: 0.7,
            handle_shadow_offset_y: 2.0,
            handle_shadow_expand: 1.0,
        }
    }
}

/// Two-state pill switch (srsynth `DoubleSwitch`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DoubleSwitchMetrics {
    /// Row height.
    pub height: f32,
    /// Pill track width.
    pub track_width: f32,
    pub track_height: f32,
    /// Gap between the track and each value label.
    pub track_padding: f32,
    pub track_border_width: f32,
    pub circle_margin: f32,
    pub circle_radius_min: f32,
    pub glow_radius_offset: f32,
    pub highlight_radius_offset: f32,
    pub circle_highlight_threshold: f32,
    /// Value label font size.
    pub font_size: f32,
}

impl Default for DoubleSwitchMetrics {
    fn default() -> Self {
        Self {
            height: 18.0,
            track_width: 30.0,
            track_height: 16.0,
            track_padding: 3.0,
            track_border_width: 1.0,
            circle_margin: 2.0,
            circle_radius_min: 3.0,
            glow_radius_offset: 2.0,
            highlight_radius_offset: 2.0,
            circle_highlight_threshold: 4.0,
            font_size: 12.0,
        }
    }
}
