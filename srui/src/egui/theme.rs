// srui - common UI for nice-plug plugins
// Copyright (c) 2026 Simone Pandolfi
//
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Light and dark themes.
//!
//! From srsynth `gui/theme.rs`. A theme has one accent hue; every slider color
//! is derived from it through the theme's [`ColorRecipe`] (Oklch steps), so a
//! different hue gives the same lightness and chroma. Only the parts used by
//! the widgets of this crate are here: the recipe steps for knobs, segmented
//! switches and disabled states, the module categories and the other panels of
//! srsynth are left out until a widget needs them.

use ::egui::{Color32, Context, vec2};

use super::color::{oklch_adjust, oklch_color};

/// Text color of the dark theme.
const DARK_TEXT_COLOR: Color32 = Color32::from_rgb(220, 225, 235);
/// Text color of the light theme.
const LIGHT_TEXT_COLOR: Color32 = Color32::from_rgb(50, 50, 70);

/// Accent hue (Oklch degrees) of the dark theme: srsynth's audio modules.
pub const DARK_ACCENT_HUE: f32 = 233.0;
/// Accent hue (Oklch degrees) of the light theme: srsynth's audio modules.
pub const LIGHT_ACCENT_HUE: f32 = 203.9;

/// Spacing between widgets (srsynth `WIDGET_SPACING`).
const WIDGET_SPACING: f32 = 5.0;

// ============================================================================
// THEME KIND
// ============================================================================

/// The available themes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeKind {
    #[default]
    Dark,
    Light,
}

impl ThemeKind {
    /// Human-readable name.
    pub fn label(self) -> &'static str {
        match self {
            ThemeKind::Dark => "Dark",
            ThemeKind::Light => "Light",
        }
    }

    /// The other theme.
    pub fn toggled(self) -> Self {
        match self {
            ThemeKind::Dark => ThemeKind::Light,
            ThemeKind::Light => ThemeKind::Dark,
        }
    }
}

// ============================================================================
// COLOR RECIPE
// ============================================================================

/// Oklch steps that derive every slider color from one accent hue.
///
/// The accent (BASE) color is built from `base_l`, `base_c` and the hue
/// ([`ColorRecipe::base_color`]). Each variant is a step from a source color
/// through [`oklch_adjust`]: `*_dl` adds to the Oklch lightness, `*_ck`
/// multiplies the chroma; the hue never changes. A light theme mirrors the dark
/// one with the signs of the interaction steps inverted.
#[derive(Debug, Clone, Copy)]
pub struct ColorRecipe {
    /// BASE lightness and chroma, common to every hue of the theme.
    base_l: f32,
    base_c: f32,

    /// Fill, normal: step from BASE.
    fill_normal_dl: f32,
    fill_normal_ck: f32,
    /// Fill, dragged: step from the normal fill.
    fill_dragged_dl: f32,
    fill_dragged_ck: f32,

    /// Track, normal: step from BASE.
    track_dl: f32,
    track_ck: f32,
    /// Track, hover: step from the normal track.
    track_hover_dl: f32,
    track_hover_ck: f32,

    /// Handle, hover and dragged: steps from BASE (the normal handle is BASE).
    handle_hover_dl: f32,
    handle_hover_ck: f32,
    handle_dragged_dl: f32,
    handle_dragged_ck: f32,

    /// Handle line, at rest and while dragged: steps from BASE.
    handle_line_dl: f32,
    handle_line_ck: f32,
    handle_line_dragged_dl: f32,
    handle_line_dragged_ck: f32,
}

impl ColorRecipe {
    /// The BASE color of `hue_degrees` (Oklch hue, 0.0..360.0).
    pub fn base_color(&self, hue_degrees: f32) -> Color32 {
        oklch_color(self.base_l, self.base_c, hue_degrees)
    }
}

/// Dark theme recipe (srsynth `DARK_RECIPE`).
pub const DARK_RECIPE: ColorRecipe = ColorRecipe {
    base_l: 0.79,
    base_c: 0.125,

    fill_normal_dl: -0.033,
    fill_normal_ck: 1.169,
    fill_dragged_dl: 0.076,
    fill_dragged_ck: 0.669,

    track_dl: -0.38,
    track_ck: 0.501,
    track_hover_dl: 0.07,
    track_hover_ck: 1.208,

    // Handle: lighter with interaction.
    handle_hover_dl: 0.05,
    handle_hover_ck: 0.92,
    handle_dragged_dl: 0.10,
    handle_dragged_ck: 0.80,

    // Handle line: dark on the light handle bodies.
    handle_line_dl: -0.50,
    handle_line_ck: 0.46,
    handle_line_dragged_dl: -0.55,
    handle_line_dragged_ck: 0.38,
};

/// Light theme recipe (srsynth `LIGHT_RECIPE`).
pub const LIGHT_RECIPE: ColorRecipe = ColorRecipe {
    base_l: 0.64,
    base_c: 0.108,

    fill_normal_dl: -0.013,
    fill_normal_ck: 0.972,
    fill_dragged_dl: -0.094,
    fill_dragged_ck: 0.838,

    track_dl: 0.175,
    track_ck: 0.528,
    track_hover_dl: -0.046,
    track_hover_ck: 1.211,

    // Handle: darker with interaction.
    handle_hover_dl: -0.05,
    handle_hover_ck: 0.92,
    handle_dragged_dl: -0.10,
    handle_dragged_ck: 0.80,

    // Handle line: dark at rest, light while dragged.
    handle_line_dl: -0.40,
    handle_line_ck: 0.37,
    handle_line_dragged_dl: 0.32,
    handle_line_dragged_ck: 0.22,
};

/// `(normal, dragged)` fill colors.
fn fill_variants(base: Color32, recipe: &ColorRecipe) -> (Color32, Color32) {
    let normal = oklch_adjust(base, recipe.fill_normal_dl, recipe.fill_normal_ck);
    let dragged = oklch_adjust(normal, recipe.fill_dragged_dl, recipe.fill_dragged_ck);
    (normal, dragged)
}

/// `(normal, hover)` track colors.
fn track_variants(base: Color32, recipe: &ColorRecipe) -> (Color32, Color32) {
    let normal = oklch_adjust(base, recipe.track_dl, recipe.track_ck);
    let hover = oklch_adjust(normal, recipe.track_hover_dl, recipe.track_hover_ck);
    (normal, hover)
}

/// `(normal, hover, dragged)` handle colors: the normal handle is BASE.
fn handle_variants(base: Color32, recipe: &ColorRecipe) -> (Color32, Color32, Color32) {
    (
        base,
        oklch_adjust(base, recipe.handle_hover_dl, recipe.handle_hover_ck),
        oklch_adjust(base, recipe.handle_dragged_dl, recipe.handle_dragged_ck),
    )
}

/// `(line, line_dragged)` handle line colors.
fn handle_line_variants(base: Color32, recipe: &ColorRecipe) -> (Color32, Color32) {
    (
        oklch_adjust(base, recipe.handle_line_dl, recipe.handle_line_ck),
        oklch_adjust(
            base,
            recipe.handle_line_dragged_dl,
            recipe.handle_line_dragged_ck,
        ),
    )
}

// ============================================================================
// WIDGET COLORS
// ============================================================================

/// Slider colors.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SliderColors {
    /// Dark theme: the fill is drawn as a glow.
    pub is_dark: bool,
    pub track_normal: Color32,
    pub track_hover: Color32,
    pub fill_normal: Color32,
    pub fill_dragged: Color32,
    /// Center mark of a bipolar slider.
    pub tick: Color32,
    pub handle_normal: Color32,
    pub handle_hover: Color32,
    pub handle_dragged: Color32,
    pub handle_glow: Color32,
    pub handle_line: Color32,
    pub handle_line_dragged: Color32,
    /// Drop shadow beneath the handle.
    pub handle_shadow: Color32,
    /// Border around the handle.
    pub handle_border: Color32,
    pub value_text: Color32,
}

impl SliderColors {
    /// The colors of `base` through `recipe` (srsynth `SliderTheme::new`).
    pub fn new(
        base: Color32,
        recipe: &ColorRecipe,
        is_dark: bool,
        handle_shadow: Color32,
        tick: Color32,
        value_text: Color32,
    ) -> Self {
        let (fill_normal, fill_dragged) = fill_variants(base, recipe);
        let (track_normal, track_hover) = track_variants(base, recipe);
        let (handle_normal, handle_hover, handle_dragged) = handle_variants(base, recipe);
        let (handle_line, handle_line_dragged) = handle_line_variants(base, recipe);
        Self {
            is_dark,
            track_normal,
            track_hover,
            fill_normal,
            fill_dragged,
            tick,
            handle_normal,
            handle_hover,
            handle_dragged,
            handle_glow: base,
            handle_line,
            handle_line_dragged,
            handle_shadow,
            handle_border: Color32::from_gray(90),
            value_text,
        }
    }
}

/// Two-state pill switch colors (srsynth `DoubleSwitchTheme`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DoubleSwitchColors {
    pub track_hover: Color32,
    pub track_normal: Color32,
    pub track_border: Color32,
    /// Label of the selected state.
    pub label_active: Color32,
    /// Label of the other state.
    pub label_inactive: Color32,
    pub circle_fill: Color32,
    pub circle_hover: Color32,
    pub circle_inner: Color32,
    /// Glow around the circle on hover (alpha in the bytes).
    pub circle_glow: Color32,
}

// ============================================================================
// THEME
// ============================================================================

/// A complete theme: egui visuals and widget colors.
#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    pub kind: ThemeKind,
    /// Window and panel background.
    pub background: Color32,
    /// Background of text fields and inactive egui widgets.
    pub surface: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    /// Parameter label color.
    pub label: Color32,
    pub slider: SliderColors,
    pub double_switch: DoubleSwitchColors,
}

impl Default for Theme {
    fn default() -> Self {
        Self::dark()
    }
}

impl Theme {
    /// The theme of `kind`.
    pub fn from_kind(kind: ThemeKind) -> Self {
        match kind {
            ThemeKind::Dark => Self::dark(),
            ThemeKind::Light => Self::light(),
        }
    }

    /// Dark theme (srsynth `Theme::dark`, audio palette).
    pub fn dark() -> Self {
        let base = DARK_RECIPE.base_color(DARK_ACCENT_HUE);
        Self {
            kind: ThemeKind::Dark,
            background: Color32::from_rgb(15, 20, 30),
            surface: Color32::from_rgb(25, 30, 40),
            accent: Color32::from_rgb(70, 140, 255),
            accent_hover: Color32::from_rgb(100, 170, 255),
            text_primary: DARK_TEXT_COLOR,
            text_secondary: Color32::from_rgb(150, 160, 180),
            label: Color32::LIGHT_GRAY,
            slider: SliderColors::new(
                base,
                &DARK_RECIPE,
                true,
                Color32::from_rgba_unmultiplied(0, 0, 0, 90),
                Color32::from_gray(100),
                DARK_TEXT_COLOR,
            ),
            double_switch: DoubleSwitchColors {
                track_hover: Color32::from_gray(70),
                track_normal: Color32::from_gray(60),
                track_border: Color32::from_gray(100),
                label_active: DARK_TEXT_COLOR,
                label_inactive: Color32::from_gray(120),
                circle_fill: base,
                circle_hover: Color32::from_rgb(120, 170, 255),
                circle_inner: Color32::from_rgb(80, 130, 235),
                circle_glow: Color32::from_rgba_premultiplied(100, 150, 255, 40),
            },
        }
    }

    /// Light theme (srsynth `Theme::light`, audio palette).
    pub fn light() -> Self {
        let base = LIGHT_RECIPE.base_color(LIGHT_ACCENT_HUE);
        Self {
            kind: ThemeKind::Light,
            background: Color32::from_rgb(252, 245, 237),
            surface: Color32::from_rgb(252, 245, 237),
            accent: base,
            accent_hover: Color32::from_rgb(70, 120, 220),
            text_primary: LIGHT_TEXT_COLOR,
            text_secondary: Color32::from_rgb(80, 80, 90),
            label: Color32::from_rgb(31, 41, 55),
            slider: SliderColors::new(
                base,
                &LIGHT_RECIPE,
                false,
                Color32::from_rgba_unmultiplied(100, 105, 120, 70),
                Color32::from_rgb(160, 165, 185),
                LIGHT_TEXT_COLOR,
            ),
            double_switch: DoubleSwitchColors {
                track_hover: Color32::from_rgb(185, 190, 205),
                track_normal: Color32::from_rgb(200, 200, 215),
                track_border: Color32::from_rgb(160, 165, 180),
                label_active: LIGHT_TEXT_COLOR,
                label_inactive: Color32::from_rgb(160, 165, 180),
                circle_fill: base,
                circle_hover: Color32::from_rgb(70, 120, 220),
                circle_inner: Color32::from_rgb(30, 80, 180),
                circle_glow: Color32::from_rgba_premultiplied(50, 100, 200, 40),
            },
        }
    }

    /// Applies the theme to egui's own widgets and panels (srsynth
    /// `Theme::apply`). Call it when the theme changes, not every frame.
    pub fn apply(&self, ctx: &Context) {
        let mut style = (*ctx.global_style()).clone();
        let v = &mut style.visuals;

        v.dark_mode = self.kind == ThemeKind::Dark;
        v.override_text_color = Some(self.text_primary);
        v.window_fill = self.background;
        v.panel_fill = self.background;
        v.extreme_bg_color = self.surface;

        v.widgets.noninteractive.bg_fill = self.surface;
        v.widgets.noninteractive.weak_bg_fill = self.surface;
        v.widgets.noninteractive.fg_stroke.color = self.text_secondary;

        v.widgets.inactive.bg_fill = self.surface;
        v.widgets.inactive.weak_bg_fill = self.surface;
        v.widgets.inactive.fg_stroke.color = self.text_primary;

        v.widgets.hovered.bg_fill = self.accent_hover;
        v.widgets.hovered.weak_bg_fill = self.accent_hover;
        v.widgets.hovered.fg_stroke.color = self.text_primary;

        v.widgets.active.bg_fill = self.accent;
        v.widgets.active.weak_bg_fill = self.accent;
        v.widgets.active.fg_stroke.color = self.text_primary;

        v.selection.bg_fill = self.accent;
        v.selection.stroke.color = self.accent;

        style.spacing.item_spacing = vec2(WIDGET_SPACING, WIDGET_SPACING);
        style.spacing.button_padding = vec2(8.0, 4.0);

        ctx.set_global_style(style);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::egui::color::oklch_components;

    /// Modpatch hues of srsynth: a second hue to check the recipes on.
    const DARK_MODPATCH_HUE: f32 = 46.5;
    const LIGHT_MODPATCH_HUE: f32 = 55.0;

    /// Largest accepted difference of Oklch lightness or chroma between two
    /// hues; 8-bit rounding alone accounts for about 0.004.
    const TOLERANCE: f32 = 0.01;

    fn derived(base: Color32, recipe: &ColorRecipe) -> [(&'static str, Color32); 9] {
        let (fill_normal, fill_dragged) = fill_variants(base, recipe);
        let (track_normal, track_hover) = track_variants(base, recipe);
        let (handle_normal, handle_hover, handle_dragged) = handle_variants(base, recipe);
        let (handle_line, handle_line_dragged) = handle_line_variants(base, recipe);
        [
            ("fill_normal", fill_normal),
            ("fill_dragged", fill_dragged),
            ("track_normal", track_normal),
            ("track_hover", track_hover),
            ("handle_normal", handle_normal),
            ("handle_hover", handle_hover),
            ("handle_dragged", handle_dragged),
            ("handle_line", handle_line),
            ("handle_line_dragged", handle_line_dragged),
        ]
    }

    fn assert_uniform(recipe: &ColorRecipe, hue_a: f32, hue_b: f32) {
        let a = derived(recipe.base_color(hue_a), recipe);
        let b = derived(recipe.base_color(hue_b), recipe);
        for ((name, ca), (_, cb)) in a.iter().zip(b.iter()) {
            let (la, cha, _) = oklch_components(*ca);
            let (lb, chb, _) = oklch_components(*cb);
            assert!(
                (la - lb).abs() < TOLERANCE,
                "{name}: lightness {la} vs {lb}"
            );
            assert!(
                (cha - chb).abs() < TOLERANCE,
                "{name}: chroma {cha} vs {chb}"
            );
        }
    }

    #[test]
    fn dark_recipe_is_uniform_across_hues() {
        assert_uniform(&DARK_RECIPE, DARK_ACCENT_HUE, DARK_MODPATCH_HUE);
    }

    #[test]
    fn light_recipe_is_uniform_across_hues() {
        assert_uniform(&LIGHT_RECIPE, LIGHT_ACCENT_HUE, LIGHT_MODPATCH_HUE);
    }

    #[test]
    fn kinds_build_their_own_theme() {
        assert_eq!(Theme::from_kind(ThemeKind::Dark).kind, ThemeKind::Dark);
        assert_eq!(Theme::from_kind(ThemeKind::Light).kind, ThemeKind::Light);
        assert!(Theme::dark().slider.is_dark);
        assert!(!Theme::light().slider.is_dark);
        assert_eq!(ThemeKind::Dark.toggled(), ThemeKind::Light);
    }
}
