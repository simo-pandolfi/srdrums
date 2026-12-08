// srui - common UI for nice-plug plugins
// Copyright (c) 2026 Simone Pandolfi
//
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Oklch helpers: perceptually uniform lightness, chroma and hue.
//!
//! From srsynth `gui/slot_colors.rs` (`colors` module), Oklch part only.

use ::egui::Color32;
use palette::convert::FromColorUnclamped;
use palette::{FromColor, IsWithinBounds, Oklch, Srgb};

/// Converts a `Color32` (alpha ignored) to Oklch.
fn color32_to_oklch(color: Color32) -> Oklch {
    let srgb = Srgb::new(
        color.r() as f32 / 255.0,
        color.g() as f32 / 255.0,
        color.b() as f32 / 255.0,
    );
    Oklch::from_color(srgb)
}

/// Converts an Oklch color to an opaque `Color32`.
///
/// If the color falls outside the sRGB gamut, chroma is reduced (lightness
/// and hue fixed) to the largest value that still fits, found by bisection.
/// Clipping channels instead would shift the hue.
fn oklch_to_color32(color: Oklch) -> Color32 {
    let to_srgb = |chroma: f32| Srgb::from_color_unclamped(Oklch::new(color.l, chroma, color.hue));

    let mut rgb = to_srgb(color.chroma);
    if !rgb.is_within_bounds() {
        let (mut lo, mut hi) = (0.0_f32, color.chroma);
        for _ in 0..20 {
            let mid = 0.5 * (lo + hi);
            if to_srgb(mid).is_within_bounds() {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        rgb = to_srgb(lo);
    }

    let to_u8 = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgb(to_u8(rgb.red), to_u8(rgb.green), to_u8(rgb.blue))
}

/// Builds an opaque color from Oklch components: `lightness` 0.0..=1.0,
/// `chroma` (about 0.0..=0.3 in sRGB) and `hue_degrees` 0.0..=360.0.
/// Out-of-gamut requests keep lightness and hue and lose chroma.
pub fn oklch_color(lightness: f32, chroma: f32, hue_degrees: f32) -> Color32 {
    oklch_to_color32(Oklch::new(
        lightness.clamp(0.0, 1.0),
        chroma.max(0.0),
        hue_degrees,
    ))
}

/// Rebuilds `color` in Oklch with lightness shifted by `delta_l` (Oklch L
/// units, 0.0..=1.0) and chroma scaled by the factor `chroma_k`; the hue and
/// the alpha are kept. Out-of-gamut results lose chroma.
pub fn oklch_adjust(color: Color32, delta_l: f32, chroma_k: f32) -> Color32 {
    let src = color32_to_oklch(color);
    let adjusted = Oklch::new(
        (src.l + delta_l).clamp(0.0, 1.0),
        (src.chroma * chroma_k).max(0.0),
        src.hue,
    );
    let out = oklch_to_color32(adjusted);
    Color32::from_rgba_unmultiplied(out.r(), out.g(), out.b(), color.a())
}

/// The Oklch components of `color` as `(lightness, chroma, hue_degrees)`,
/// with the hue in 0.0..360.0. For diagnostics and tests.
pub fn oklch_components(color: Color32) -> (f32, f32, f32) {
    let lch = color32_to_oklch(color);
    (lch.l, lch.chroma, lch.hue.into_positive_degrees())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adjust_identity_is_within_rounding() {
        let c = Color32::from_rgb(91, 200, 254);
        let out = oklch_adjust(c, 0.0, 1.0);
        assert!(out.r().abs_diff(c.r()) <= 1);
        assert!(out.g().abs_diff(c.g()) <= 1);
        assert!(out.b().abs_diff(c.b()) <= 1);
    }

    #[test]
    fn color_roundtrips_through_components() {
        let c = oklch_color(0.79, 0.125, 233.0);
        let (l, chroma, hue) = oklch_components(c);
        assert!((l - 0.79).abs() < 0.01);
        assert!((chroma - 0.125).abs() < 0.01);
        assert!((hue - 233.0).abs() < 2.0);
    }

    #[test]
    fn out_of_gamut_keeps_lightness_and_hue() {
        let c = oklch_color(0.80, 0.30, 233.0);
        let (l, chroma, hue) = oklch_components(c);
        assert!((l - 0.80).abs() < 0.01);
        assert!(chroma < 0.30);
        assert!((hue - 233.0).abs() < 2.0);
    }
}
