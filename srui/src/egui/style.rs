// srui - common UI for nice-plug plugins
// Copyright (c) 2026 Simone Pandolfi
//
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Colors and sizes of each widget kind, built from a [`Theme`] (srsynth
//! `gui/slot_style.rs`). A widget takes only its own style, never the theme.

use super::metrics::{DoubleSwitchMetrics, HSliderMetrics, SliderMetrics};
use super::theme::{DoubleSwitchColors, SliderColors, Theme};

/// Horizontal slider style.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SliderStyle {
    pub colors: SliderColors,
    pub slider_metrics: SliderMetrics,
    pub hslider_metrics: HSliderMetrics,
}

/// Two-state switch style.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SwitchStyle {
    pub colors: DoubleSwitchColors,
    pub metrics: DoubleSwitchMetrics,
}

/// The styles of every widget of the crate, for one theme.
#[derive(Debug, Clone, PartialEq)]
pub struct WidgetStyles {
    pub slider: SliderStyle,
    pub switch: SwitchStyle,
}

impl WidgetStyles {
    /// The styles of `theme`, with the default sizes.
    pub fn new(theme: &Theme) -> Self {
        Self {
            slider: SliderStyle {
                colors: theme.slider,
                slider_metrics: SliderMetrics::default(),
                hslider_metrics: HSliderMetrics::default(),
            },
            switch: SwitchStyle {
                colors: theme.double_switch,
                metrics: DoubleSwitchMetrics::default(),
            },
        }
    }
}
