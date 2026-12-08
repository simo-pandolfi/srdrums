// srui - common UI for nice-plug plugins
// Copyright (c) 2026 Simone Pandolfi
//
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Host gestures of the widgets, with egui driven by simulated mouse input and
//! a `GuiContext` of our own that records every call (02/D24-A).
//!
//! Each parameter value written must be inside a `begin_set_parameter` /
//! `end_set_parameter` pair, and no gesture may stay open. The same scenario
//! is run on nice-plug-egui's `ParamSlider`, which fails it: a click without
//! movement leaves its gesture open, and the next slider writes outside any
//! gesture (the warnings of nice-plug's debug build, 2026-12-05).

use std::cell::Cell;
use std::sync::{Arc, Mutex};

use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Ui, vec2};
use nice_plug::context::gui::{GuiContext, GuiContextInner};
use nice_plug::prelude::*;
use nice_plug_egui::widgets::ParamSlider;
use srui::egui::slider::slider_horizontal;
use srui::egui::style::WidgetStyles;
use srui::egui::switch::param_switch;
use srui::egui::theme::Theme;

/// Slider width in the tests.
const WIDTH: f32 = 200.0;

#[derive(Debug, Clone, PartialEq)]
enum Call {
    Begin(String),
    Set(String),
    End(String),
}

/// A `GuiContext` that applies the values and records the calls.
#[derive(Default)]
struct Recorder {
    calls: Mutex<Vec<Call>>,
}

impl GuiContextInner for Recorder {
    fn plugin_api(&self) -> PluginApi {
        PluginApi::Standalone
    }
    unsafe fn raw_begin_set_parameter(&self, p: ParamPtr) {
        let name = unsafe { p.name() }.to_string();
        self.calls.lock().unwrap().push(Call::Begin(name));
    }
    unsafe fn raw_set_parameter_normalized(&self, p: ParamPtr, v: f32) {
        unsafe { p._internal_set_normalized_value(v) };
        let name = unsafe { p.name() }.to_string();
        self.calls.lock().unwrap().push(Call::Set(name));
    }
    unsafe fn raw_end_set_parameter(&self, p: ParamPtr) {
        let name = unsafe { p.name() }.to_string();
        self.calls.lock().unwrap().push(Call::End(name));
    }
    fn get_state(&self) -> PluginState {
        unimplemented!()
    }
    fn set_state(&self, _s: PluginState) {}
    fn request_restart(&self) {}
}

/// Gesture violations in `calls`: values outside a gesture, gestures ended
/// without a beginning, begun twice, or left open.
fn violations(calls: &[Call]) -> Vec<String> {
    let mut open: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for c in calls {
        match c {
            Call::Begin(n) => {
                if open.contains(n) {
                    out.push(format!("begin twice: {n}"));
                }
                open.push(n.clone());
            }
            Call::Set(n) => {
                if !open.contains(n) {
                    out.push(format!("set outside a gesture: {n}"));
                }
            }
            Call::End(n) => match open.iter().position(|o| o == n) {
                Some(i) => {
                    open.remove(i);
                }
                None => out.push(format!("end without begin: {n}")),
            },
        }
    }
    out.extend(open.into_iter().map(|n| format!("left open: {n}")));
    out
}

/// egui with simulated time and mouse.
struct Driver {
    ctx: egui::Context,
    time: f64,
}

impl Driver {
    fn new() -> Self {
        Self {
            ctx: egui::Context::default(),
            time: 0.0,
        }
    }

    fn frame(&mut self, events: Vec<Event>, ui_fn: impl FnMut(&mut Ui)) {
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(600.0, 400.0))),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        self.time += 1.0 / 60.0;
        self.ctx.run_ui(raw, ui_fn).drop_without_applying_deltas();
    }

    fn wait(&mut self, seconds: f64, ui_fn: impl FnMut(&mut Ui)) {
        self.time += seconds;
        self.frame(Vec::new(), ui_fn);
    }
}

fn moved(p: Pos2) -> Event {
    Event::PointerMoved(p)
}

fn button(p: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos: p,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

/// Clicks the first widget without moving, then drags the second one. `draw`
/// lays out both and returns their rects.
fn click_then_drag(mut draw: impl FnMut(&mut Ui) -> (Rect, Rect)) {
    let mut d = Driver::new();
    let rects = Cell::new((Rect::NOTHING, Rect::NOTHING));
    let mut ui_fn = |ui: &mut Ui| rects.set(draw(ui));

    d.frame(Vec::new(), &mut ui_fn);
    let (a, b) = rects.get();

    // Click on the first one at 3/4 of its width (the value is 0.5), without
    // moving.
    let p = Pos2::new(a.min.x + 0.75 * a.width(), a.center().y);
    d.frame(vec![moved(p), button(p, true)], &mut ui_fn);
    d.frame(vec![button(p, false)], &mut ui_fn);
    d.wait(1.0, &mut ui_fn);

    // Drag the second one.
    let mut p = Pos2::new(b.min.x + 20.0, b.center().y);
    d.frame(vec![moved(p), button(p, true)], &mut ui_fn);
    for _ in 0..10 {
        p.x += 5.0;
        d.frame(vec![moved(p)], &mut ui_fn);
    }
    d.frame(vec![button(p, false)], &mut ui_fn);
    d.wait(1.0, &mut ui_fn);
}

fn float_param(name: &str) -> FloatParam {
    FloatParam::new(name, 0.5, FloatRange::Linear { min: 0.0, max: 1.0 })
}

#[test]
fn srui_slider_keeps_every_value_inside_a_gesture() {
    let recorder = Arc::new(Recorder::default());
    let gui = GuiContext::new(recorder.clone());
    let setter = gui.param_setter();
    let (a, b) = (float_param("A"), float_param("B"));
    let styles = WidgetStyles::new(&Theme::dark());

    click_then_drag(|ui| {
        let ra = slider_horizontal(ui, &a, &setter, &styles.slider, WIDTH, false).rect;
        let rb = slider_horizontal(ui, &b, &setter, &styles.slider, WIDTH, false).rect;
        (ra, rb)
    });

    let calls = recorder.calls.lock().unwrap().clone();
    assert!(calls.contains(&Call::Set("A".into())), "{calls:?}");
    assert!(calls.contains(&Call::Set("B".into())), "{calls:?}");
    assert_eq!(violations(&calls), Vec::<String>::new(), "{calls:?}");
}

#[test]
fn nice_plug_egui_slider_leaves_a_gesture_open_after_a_click() {
    let recorder = Arc::new(Recorder::default());
    let gui = GuiContext::new(recorder.clone());
    let setter = gui.param_setter();
    let (a, b) = (float_param("A"), float_param("B"));

    click_then_drag(|ui| {
        let ra = ui
            .add(ParamSlider::for_param(&a, &setter).with_width(WIDTH))
            .rect;
        let rb = ui
            .add(ParamSlider::for_param(&b, &setter).with_width(WIDTH))
            .rect;
        (ra, rb)
    });

    let calls = recorder.calls.lock().unwrap().clone();
    let v = violations(&calls);
    assert!(v.contains(&"left open: A".to_string()), "{v:?} {calls:?}");
    assert!(
        v.contains(&"set outside a gesture: B".to_string()),
        "{v:?} {calls:?}"
    );
}

#[test]
fn srui_slider_moves_a_stepped_parameter_with_a_slow_drag() {
    let recorder = Arc::new(Recorder::default());
    let gui = GuiContext::new(recorder.clone());
    let setter = gui.param_setter();
    // 32 positions, as the rhythm group: a step is 1/31 of the travel, about
    // 6.5 points on 200; the drag moves 1 point per frame.
    let group = IntParam::new("Group", 0, IntRange::Linear { min: 0, max: 31 });
    let styles = WidgetStyles::new(&Theme::dark());

    let mut d = Driver::new();
    let rect = Cell::new(Rect::NOTHING);
    let mut ui_fn = |ui: &mut Ui| {
        rect.set(slider_horizontal(ui, &group, &setter, &styles.slider, WIDTH, false).rect);
    };
    d.frame(Vec::new(), &mut ui_fn);
    let r = rect.get();

    let mut p = Pos2::new(r.min.x + 3.0, r.center().y);
    d.frame(vec![moved(p), button(p, true)], &mut ui_fn);
    for _ in 0..60 {
        p.x += 1.0;
        d.frame(vec![moved(p)], &mut ui_fn);
    }
    d.frame(vec![button(p, false)], &mut ui_fn);

    // 60 points of 200 at sensitivity 1 is 0.3 of the travel, about 9 steps;
    // egui starts the drag after a few points, so at least 7.
    let v = group.value();
    assert!((7..=10).contains(&v), "group = {v}");
    let calls = recorder.calls.lock().unwrap().clone();
    assert_eq!(violations(&calls), Vec::<String>::new(), "{calls:?}");
}

#[test]
fn srui_switch_toggles_inside_a_gesture() {
    let recorder = Arc::new(Recorder::default());
    let gui = GuiContext::new(recorder.clone());
    let setter = gui.param_setter();
    let on = BoolParam::new("Sequencer", false);
    let styles = WidgetStyles::new(&Theme::light());

    let mut d = Driver::new();
    let rect = Cell::new(Rect::NOTHING);
    let mut ui_fn = |ui: &mut Ui| {
        rect.set(param_switch(ui, &on, &setter, "Off", "On", WIDTH, &styles.switch).rect);
    };
    d.frame(Vec::new(), &mut ui_fn);
    let p = rect.get().center();
    d.frame(vec![moved(p), button(p, true)], &mut ui_fn);
    d.frame(vec![button(p, false)], &mut ui_fn);

    assert!(on.value());
    let calls = recorder.calls.lock().unwrap().clone();
    assert_eq!(
        calls,
        vec![
            Call::Begin("Sequencer".into()),
            Call::Set("Sequencer".into()),
            Call::End("Sequencer".into())
        ]
    );
}
