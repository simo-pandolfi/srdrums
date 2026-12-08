// srui - common UI for nice-plug plugins
// Copyright (c) 2026 Simone Pandolfi
//
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Horizontal slider for any nice-plug parameter.
//!
//! Adapted from srsynth `gui/slider_widget.rs` (`render_slider_horizontal_core`).
//! Left out: the vertical slider and the variant with an enable switch.
//!
//! Interaction:
//! - drag: relative change, Shift fine, Ctrl coarse;
//! - click: jump to the position;
//! - double-click: default value.
//!
//! Two fixes over srsynth (02/D24-A):
//! 1. the gesture opens before the first value of a drag (`drag_started()` and
//!    `dragged()` are both true in the first frame of a drag in egui 0.37);
//! 2. a drag accumulates from the value it started at, instead of adding each
//!    frame's delta to the current value: a stepped parameter (integer, bool,
//!    enum) is rounded to its step at every write, so small deltas were lost and
//!    a slow drag never moved it.
//!
//! Every write is inside a `begin_set_parameter` / `end_set_parameter` pair.

use ::egui::{
    Align2, Color32, CornerRadius, FontId, Id, Painter, Pos2, Rect, Response, Sense, Stroke,
    StrokeKind, Ui, Vec2,
};
use nice_plug::params::Param;
use nice_plug::prelude::ParamSetter;

use super::style::SliderStyle;

// ---- value text placement (srsynth) -----------------------------------------

/// Margin between the value text and the ends of the travel.
const VALUE_TEXT_MARGIN_SIDE: f32 = 4.0;
/// Margin between the value text and the bottom of the widget.
const VALUE_TEXT_MARGIN_BOTTOM: f32 = 5.0;
/// Assumed worst-case length (characters) of a value text, for the overlap
/// estimate only.
const VALUE_TEXT_EST_CHARS: f32 = 10.0;
/// Average glyph width as a fraction of the font size, for the estimate.
const VALUE_TEXT_AVG_CHAR_WIDTH_FACTOR: f32 = 0.58;
/// Extra margin before the text goes back to the right side (no flicker).
const VALUE_TEXT_HYSTERESIS_MARGIN: f32 = 6.0;
/// Width of the border drawn around the track, in the fill color.
const TRACK_BORDER_WIDTH: f32 = 0.75;

/// State of a drag, kept in egui's memory under the slider's id.
#[derive(Debug, Clone, Copy, PartialEq)]
struct DragState {
    /// Normalized value when the drag started.
    start: f32,
    /// Normalized travel since then (start + travel stays in 0..=1).
    travel: f32,
}

/// New travel after a drag step of `delta` (normalized, already scaled by
/// the sensitivity), kept so that `start + travel` stays in 0..=1: dragging
/// back from beyond an end moves the value at once.
pub fn drag_travel(start: f32, travel: f32, delta: f32) -> f32 {
    (start + travel + delta).clamp(0.0, 1.0) - start
}

/// Writes `target` (normalized) if the parameter, rounded to its steps, would
/// change. The caller has opened the gesture.
fn set_if_changed<P: Param>(param: &P, setter: &ParamSetter, target: f32, current: f32) {
    let snapped = param.preview_normalized(param.preview_plain(target));
    if snapped != current {
        setter.set_parameter_normalized(param, snapped);
    }
}

/// Text of the parameter's value: [`Param::to_string`], with a leading number
/// of more than 3 decimals rounded to 3 and its trailing zeros removed (srsynth
/// `format_param_value`; a plain `FloatParam` prints a raw `f32` such as
/// `0.38000003`).
pub fn format_param_value<P: Param>(param: &P) -> String {
    let value_str = param.to_string();
    let parts: Vec<&str> = value_str.splitn(2, ' ').collect();
    if let Some(number_str) = parts.first() {
        let decimals = number_str.split_once('.').map_or(0, |(_, d)| d.len());
        if decimals <= 3 {
            return value_str;
        }
        if let Ok(value) = number_str.parse::<f32>() {
            let formatted = format!("{value:.3}");
            let trimmed = formatted.trim_end_matches('0').trim_end_matches('.');
            return if parts.len() > 1 {
                format!("{trimmed} {}", parts[1])
            } else {
                trimmed.to_string()
            };
        }
    }
    value_str
}

// ---- drawing (srsynth) --------------------------------------------------------

/// Which side of the fill rect stays square (faces the handle).
#[derive(Debug, Clone, Copy)]
enum FlatSide {
    Right,
    All,
}

fn fill_rounding(radius: u8, flat_side: FlatSide) -> CornerRadius {
    match flat_side {
        FlatSide::Right => CornerRadius {
            nw: radius,
            sw: radius,
            ne: 0,
            se: 0,
        },
        FlatSide::All => CornerRadius::ZERO,
    }
}

/// X of the handle center: the handle stays within the track.
fn handle_center_x(style: &SliderStyle, rect_min_x: f32, width: f32, normalized: f32) -> f32 {
    let half = style.hslider_metrics.handle_w / 2.0;
    rect_min_x + half + (width - style.hslider_metrics.handle_w) * normalized
}

/// Shrinks `rect` vertically by `inset` per side, never to a degenerate rect.
fn inset_y(rect: Rect, inset: f32) -> Rect {
    let max_inset = (rect.height() * 0.5 - 0.1).max(0.0);
    let clamped = inset.max(0.0).clamp(0.0, max_inset);
    Rect::from_min_max(
        Pos2::new(rect.min.x, rect.min.y + clamped),
        Pos2::new(rect.max.x, rect.max.y - clamped),
    )
}

fn draw_handle(
    style: &SliderStyle,
    painter: &Painter,
    cx: f32,
    cy: f32,
    hovered: bool,
    dragged: bool,
) {
    let c = &style.colors;
    let m = &style.hslider_metrics;
    let half_w = m.handle_w / 2.0;
    let half_h = m.handle_h / 2.0;
    let handle = Rect::from_min_max(
        Pos2::new(cx - half_w, cy - half_h),
        Pos2::new(cx + half_w, cy + half_h),
    );

    // Drop shadow.
    let shadow = handle
        .translate(Vec2::new(0.0, m.handle_shadow_offset_y))
        .expand(m.handle_shadow_expand);
    painter.rect_filled(shadow, m.handle_rounding, c.handle_shadow);

    // Glow, outermost first.
    if hovered || dragged {
        let g = c.handle_glow;
        for (i, &w) in style
            .slider_metrics
            .glow_alpha_weights
            .iter()
            .enumerate()
            .rev()
        {
            let expand = m.handle_glow_radius_step * (i + 1) as f32;
            painter.rect_filled(
                handle.expand(expand),
                m.handle_rounding + expand,
                Color32::from_rgba_unmultiplied(g.r(), g.g(), g.b(), w as u8),
            );
        }
    }

    let fill = if dragged {
        c.handle_dragged
    } else if hovered {
        c.handle_hover
    } else {
        c.handle_normal
    };
    painter.rect_filled(handle, m.handle_rounding, fill);
    painter.rect_stroke(
        handle,
        m.handle_rounding,
        Stroke::new(1.0, c.handle_border),
        StrokeKind::Outside,
    );

    let line = if dragged {
        c.handle_line_dragged
    } else {
        c.handle_line
    };
    painter.line_segment(
        [
            Pos2::new(cx - half_w + 1.0, cy),
            Pos2::new(cx + half_w - 1.0, cy),
        ],
        Stroke::new(1.0, line),
    );
}

fn draw_fill_glow(
    style: &SliderStyle,
    painter: &Painter,
    fill: Rect,
    color: Color32,
    flat_side: FlatSide,
) {
    if fill.width() <= 0.5 {
        return;
    }
    let m = &style.hslider_metrics;
    let rounding = m.travel_rounding as f32;
    for (i, &w) in style.slider_metrics.glow_alpha_weights.iter().enumerate() {
        let expand = m.glow_radius_step * (i + 1) as f32;
        painter.rect_filled(
            fill.expand2(Vec2::new(0.0, expand)),
            fill_rounding((rounding + expand) as u8, flat_side),
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), w as u8),
        );
    }
}

// ---- widget -----------------------------------------------------------------

/// Horizontal slider of `param`, `width` points wide.
///
/// `bipolar`: the fill starts at the default value instead of the left end.
/// Returns the interaction response.
pub fn slider_horizontal<P: Param>(
    ui: &mut Ui,
    param: &P,
    setter: &ParamSetter,
    style: &SliderStyle,
    width: f32,
    bipolar: bool,
) -> Response {
    let c = &style.colors;
    let sm = &style.slider_metrics;
    let m = &style.hslider_metrics;

    let center_normalized = if bipolar {
        param.default_normalized_value()
    } else {
        0.0
    };
    let normalized = param.unmodulated_normalized_value();

    // Painting area with Sense::hover; the interaction has its own stable id,
    // derived from the parameter name, so egui tracks clicks and drags across
    // frames.
    let (paint_resp, painter) = ui.allocate_painter(Vec2::new(width, m.height), Sense::hover());
    let rect = paint_resp.rect;
    let slider_id = ui.scope_id().with(("srui_hslider", param.name()));
    let response = ui.interact(rect, slider_id, Sense::click_and_drag());

    // ── Interaction ──────────────────────────────────────────────────────
    let drag_id = slider_id.with("drag");
    if response.drag_started() {
        // Before the first value of the drag (fix 1).
        setter.begin_set_parameter(param);
        ui.data_mut(|d| {
            d.insert_temp(
                drag_id,
                DragState {
                    start: normalized,
                    travel: 0.0,
                },
            )
        });
    }
    if response.dragged() {
        let sens = if ui.input(|i| i.modifiers.shift) {
            sm.drag_multiplier_fine
        } else if ui.input(|i| i.modifiers.command || i.modifiers.ctrl) {
            sm.drag_multiplier_coarse
        } else {
            sm.drag_multiplier_normal
        };
        let delta = response.drag_delta().x / width * sens;
        let mut state = ui
            .data(|d| d.get_temp::<DragState>(drag_id))
            .unwrap_or(DragState {
                start: normalized,
                travel: 0.0,
            });
        // From the start value, not from the current one (fix 2).
        state.travel = drag_travel(state.start, state.travel, delta);
        ui.data_mut(|d| d.insert_temp(drag_id, state));
        set_if_changed(param, setter, state.start + state.travel, normalized);
    }
    if response.drag_stopped() {
        setter.end_set_parameter(param);
        ui.data_mut(|d| d.remove::<DragState>(drag_id));
    }

    // double_clicked() before clicked(): egui reports both on the second click.
    if response.double_clicked() {
        setter.begin_set_parameter(param);
        setter.set_parameter_normalized(param, param.default_normalized_value());
        setter.end_set_parameter(param);
    } else if response.clicked()
        && !response.dragged()
        && let Some(p) = response.interact_pointer_pos()
    {
        let target = ((p.x - rect.min.x) / width).clamp(0.0, 1.0);
        setter.begin_set_parameter(param);
        set_if_changed(param, setter, target, normalized);
        setter.end_set_parameter(param);
    }

    // ── Drawing (with the value after the interaction) ──────────────────
    let normalized = param.unmodulated_normalized_value();
    let hovered = response.hovered();
    let dragged = response.dragged();

    let track = Rect::from_min_size(
        Pos2::new(rect.min.x, rect.center().y - m.track_height / 2.0),
        Vec2::new(width, m.track_height),
    );
    let track_color = if hovered {
        c.track_hover
    } else {
        c.track_normal
    };
    painter.rect_filled(track, m.travel_rounding, track_color);

    let fill_color = if dragged {
        c.fill_dragged
    } else {
        c.fill_normal
    };
    painter.rect_stroke(
        track,
        m.travel_rounding,
        Stroke::new(TRACK_BORDER_WIDTH, fill_color),
        StrokeKind::Inside,
    );

    let hx = handle_center_x(style, rect.min.x, width, normalized);
    if bipolar {
        let cx = rect.min.x + width * center_normalized;
        painter.line_segment(
            [
                Pos2::new(cx, track.min.y - 2.0),
                Pos2::new(cx, track.max.y + 2.0),
            ],
            Stroke::new(1.0, c.tick),
        );
        if (cx - hx).abs() > 0.5 {
            let r = if c.is_dark {
                inset_y(track, 1.0)
            } else {
                track
            };
            let fill = Rect::from_min_max(
                Pos2::new(cx.min(hx), r.min.y),
                Pos2::new(cx.max(hx), r.max.y),
            );
            if c.is_dark {
                draw_fill_glow(style, &painter, fill, fill_color, FlatSide::All);
            } else {
                painter.rect_filled(fill, CornerRadius::ZERO, fill_color);
            }
        }
    } else {
        let fw = hx - rect.min.x;
        if c.is_dark {
            let r = inset_y(track, 1.0);
            let fill = Rect::from_min_size(r.min, Vec2::new(fw, r.height()));
            draw_fill_glow(style, &painter, fill, fill_color, FlatSide::Right);
        } else {
            let fill = Rect::from_min_size(track.min, Vec2::new(fw, track.height()));
            painter.rect_filled(
                fill,
                fill_rounding(m.travel_rounding, FlatSide::Right),
                fill_color,
            );
        }
    }

    draw_handle(style, &painter, hx, rect.center().y, hovered, dragged);

    // ── Value text: right end, or left end when the handle covers it ─────
    let half_handle = m.handle_w / 2.0;
    let right_x = rect.max.x - half_handle - VALUE_TEXT_MARGIN_SIDE;
    let left_x = rect.min.x + half_handle + VALUE_TEXT_MARGIN_SIDE;
    let usable = (right_x - left_x).max(0.0);
    let est_width = (VALUE_TEXT_EST_CHARS * VALUE_TEXT_AVG_CHAR_WIDTH_FACTOR * m.value_font_size)
        .min(usable / 2.0);
    let handle_min_x = hx - half_handle;
    let handle_max_x = hx + half_handle;

    let side_id: Id = slider_id.with("value_text_side");
    let mut is_right = ui.data(|d| d.get_temp::<bool>(side_id)).unwrap_or(true);
    let right_min_x = right_x - est_width;
    if is_right {
        if handle_max_x > right_min_x && handle_min_x < right_x {
            is_right = false;
        }
    } else if handle_max_x <= right_min_x - VALUE_TEXT_HYSTERESIS_MARGIN {
        is_right = true;
    }
    ui.data_mut(|d| d.insert_temp(side_id, is_right));

    let y = rect.max.y - VALUE_TEXT_MARGIN_BOTTOM;
    let (anchor, align) = if is_right {
        (Pos2::new(right_x, y), Align2::RIGHT_BOTTOM)
    } else {
        (Pos2::new(left_x, y), Align2::LEFT_BOTTOM)
    };
    painter.text(
        anchor,
        align,
        format_param_value(param),
        FontId::proportional(m.value_font_size),
        c.value_text,
    );

    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn travel_accumulates_small_steps() {
        // 100 frames of 0.001: a stepped parameter with 1/31 per step moves
        // three steps, which per-frame rounding would have lost.
        let start = 0.0;
        let mut travel = 0.0;
        for _ in 0..100 {
            travel = drag_travel(start, travel, 0.001);
        }
        assert!((travel - 0.1).abs() < 1e-5, "{travel}");
    }

    #[test]
    fn travel_stops_at_the_ends_and_comes_back_at_once() {
        let start = 0.9;
        let travel = drag_travel(start, 0.0, 0.5);
        assert!((start + travel - 1.0).abs() < 1e-6);
        let back = drag_travel(start, travel, -0.05);
        assert!((start + back - 0.95).abs() < 1e-6);
    }
}
