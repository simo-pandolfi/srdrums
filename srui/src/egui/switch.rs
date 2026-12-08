// srui - common UI for nice-plug plugins
// Copyright (c) 2026 Simone Pandolfi
//
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Two-state pill switch: `[left value] [pill] [right value]`.
//!
//! Adapted from srsynth `gui/switch_widget.rs` (`render_switch_double`,
//! `render_toggle_switch`). The drawing is shared by two widgets:
//! - [`param_switch`]: a parameter with two states (bool, or a two-value
//!   enum or integer), written through the host;
//! - [`bool_switch`]: a plain `bool` of the editor (not a parameter).
//!
//! The parameter label is the caller's: in srsynth it sits in a label column of
//! the slot layout, which is not part of this crate yet.

use ::egui::{
    Align, Align2, FontId, Painter, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2,
};
use nice_plug::params::Param;
use nice_plug::prelude::ParamSetter;

use super::style::SwitchStyle;

/// Width of each value label so that the pill is centered in `width`
/// (srsynth `SwitchStyle::toggle_value_label_width`).
fn value_label_width(style: &SwitchStyle, width: f32, item_spacing_x: f32) -> f32 {
    let gap = style.metrics.track_padding + item_spacing_x;
    ((width - style.metrics.track_width - gap * 2.0) / 2.0).max(0.0)
}

/// A text in a rect of its own, aligned left, center or right.
fn label_in_rect(
    ui: &mut Ui,
    text: &str,
    width: f32,
    height: f32,
    font_size: f32,
    halign: Align,
    color: ::egui::Color32,
) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let (x, align2) = match halign {
        Align::LEFT => (rect.min.x, Align2::LEFT_CENTER),
        Align::Center => (rect.center().x, Align2::CENTER_CENTER),
        Align::RIGHT => (rect.max.x, Align2::RIGHT_CENTER),
    };
    ui.painter().text(
        Pos2::new(x, rect.center().y),
        align2,
        text,
        FontId::proportional(font_size),
        color,
    );
}

/// The pill and its circle (srsynth `render_toggle_switch`, standard size).
fn draw_pill(painter: &Painter, response: &Response, is_right: bool, style: &SwitchStyle) {
    let c = &style.colors;
    let m = &style.metrics;
    let rect = response.rect;
    let hovered = response.hovered();

    let track = Rect::from_center_size(rect.center(), Vec2::new(m.track_width, m.track_height));
    let bg = if hovered {
        c.track_hover
    } else {
        c.track_normal
    };
    painter.rect_filled(track, m.track_height / 2.0, bg);
    painter.rect_stroke(
        track,
        m.track_height / 2.0,
        Stroke::new(m.track_border_width, c.track_border),
        StrokeKind::Inside,
    );

    let radius = (m.track_height / 2.0 - 2.0).max(m.circle_radius_min);
    let x = if is_right {
        track.max.x - radius - m.circle_margin
    } else {
        track.min.x + radius + m.circle_margin
    };
    let center = Pos2::new(x, rect.center().y);

    if hovered {
        painter.circle_filled(center, radius + m.glow_radius_offset, c.circle_glow);
    }
    painter.circle_filled(
        center,
        radius,
        if hovered {
            c.circle_hover
        } else {
            c.circle_fill
        },
    );
    if radius > m.circle_highlight_threshold {
        painter.circle_filled(center, radius - m.highlight_radius_offset, c.circle_inner);
    }
}

/// The row `[left] [pill] [right]` in `width` points; returns the pill's
/// response (click sense).
fn switch_row(
    ui: &mut Ui,
    left: &str,
    right: &str,
    is_right: bool,
    width: f32,
    style: &SwitchStyle,
) -> Response {
    let c = &style.colors;
    let m = &style.metrics;
    let (left_color, right_color) = if is_right {
        (c.label_inactive, c.label_active)
    } else {
        (c.label_active, c.label_inactive)
    };
    ui.horizontal(|ui| {
        let w = value_label_width(style, width, ui.spacing().item_spacing.x);
        label_in_rect(ui, left, w, m.height, m.font_size, Align::RIGHT, left_color);
        ui.add_space(m.track_padding);
        let (response, painter) =
            ui.allocate_painter(Vec2::new(m.track_width, m.height), Sense::click());
        draw_pill(&painter, &response, is_right, style);
        ui.add_space(m.track_padding);
        label_in_rect(
            ui,
            right,
            w,
            m.height,
            m.font_size,
            Align::LEFT,
            right_color,
        );
        response
    })
    .inner
}

/// Two-state switch for a parameter: normalized value above 0.5 is the right
/// state.
///
/// - Click: the other state.
/// - Double-click: default value.
///
/// Each write is a complete gesture.
pub fn param_switch<P: Param>(
    ui: &mut Ui,
    param: &P,
    setter: &ParamSetter,
    left: &str,
    right: &str,
    width: f32,
    style: &SwitchStyle,
) -> Response {
    let is_right = param.unmodulated_normalized_value() > 0.5;
    let response = switch_row(ui, left, right, is_right, width, style);

    if response.clicked() {
        setter.begin_set_parameter(param);
        setter.set_parameter_normalized(param, if is_right { 0.0 } else { 1.0 });
        setter.end_set_parameter(param);
    }
    if response.double_clicked() {
        setter.begin_set_parameter(param);
        setter.set_parameter_normalized(param, param.default_normalized_value());
        setter.end_set_parameter(param);
    }
    response.on_hover_text_at_pointer(format!(
        "{}\n\nClick: {left} / {right}\nDouble-click: default",
        param.name()
    ))
}

/// Two-state switch for a plain `bool` (`true` is the right state). Click
/// toggles it; the response is marked changed.
pub fn bool_switch(
    ui: &mut Ui,
    value: &mut bool,
    left: &str,
    right: &str,
    width: f32,
    style: &SwitchStyle,
) -> Response {
    let mut response = switch_row(ui, left, right, *value, width, style);
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    response
}
