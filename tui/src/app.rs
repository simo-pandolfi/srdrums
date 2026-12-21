// srdrums - DIY 1978 Drums
// Copyright (c) 2026 Simone Pandolfi
//
// SPDX-License-Identifier: MIT OR Apache-2.0

//! What is on the terminal and what the keys do, without a real terminal: the
//! tests use it as it is.

use std::path::Path;
use std::sync::Arc;

use nice_plug::prelude::*;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use srdrums::controllers::{Controllers, MAP_FILE, MidiQueues};
use srdrums_core::params::{DrumsParams, EMPTY_SLOT};
use srparams::nice::NiceParamTable;
use srparams::{ParamReader, ParamRef, ParamWriter};
use srui::tui::style::TuiStyle;
use srui::tui::view::render_view;
use srui::ui::edit::{Edit, edit};
use srui::ui::focus::Focus;
use srui::ui::layout::Layout;
use srui::ui::view::View;

/// The layout included in the program.
const LAYOUT: &str = include_str!("../layout.toml");

/// Name of the user's layout file, in the user's folder.
const LAYOUT_FILE: &str = "layout_tui.toml";

/// Last line of the screen.
const HELP: &str =
    "Tab slot  ↑↓ parameter  ←→ value (Shift fine)  Enter on/off  0 default  Esc quit";

/// Parameters with positions that have no name: the keys skip them, as the
/// buttons of the window leave them out (03/D40).
const NAMED_VALUES: [&str; 2] = ["seq.group", "seq.rhythm"];

pub struct App {
    table: NiceParamTable,
    view: View,
    focus: Focus,
    named: Vec<ParamRef>,
    controllers: Controllers,
    style: TuiStyle,
}

impl App {
    /// Reads the layout and the map of the MIDI controllers, with the files of
    /// the user's `folder` if there are any: what is wrong there is logged and
    /// ignored.
    pub fn new(
        params: Arc<DrumsParams>,
        midi: MidiQueues,
        folder: Option<&Path>,
    ) -> Result<Self, String> {
        let file = |name| folder.map(|d| d.join(name));
        let table = NiceParamTable::new(params).map_err(|e| format!("{e:?}"))?;
        let (layout, error) =
            Layout::load(LAYOUT, file(LAYOUT_FILE).as_deref()).map_err(|e| e.to_string())?;
        if let Some(e) = error {
            nice_warn!("layout: user file ignored: {e}");
        }
        let start = layout.start_view().map_or("", |v| v.name.as_str());
        // Hidden parameters too: there is no host (02/D20-A).
        let (view, issues) = layout.resolve(start, &table, true);
        for issue in issues {
            nice_warn!("layout: {issue}");
        }
        let named = NAMED_VALUES.iter().filter_map(|id| table.get_id(id));
        Ok(Self {
            named: named.collect(),
            controllers: Controllers::open(midi, &table, file(MAP_FILE).as_deref()),
            focus: Focus::new(&view),
            view,
            table,
            style: TuiStyle::default(),
        })
    }

    pub fn draw(&self, area: Rect, buf: &mut Buffer) {
        let width = area.width as usize;
        let (first, last) = (area.y, area.bottom().saturating_sub(1));
        if area.height > 0 {
            buf.set_stringn(area.x, first, srdrums::NAME, width, self.style.header);
        }
        if area.height > 1 {
            buf.set_stringn(area.x, last, HELP, width, self.style.inactive);
        }
        let middle = Rect {
            y: first + 1,
            height: area.height.saturating_sub(2),
            ..area
        };
        let (view, table, focus) = (&self.view, &self.table, &self.focus);
        render_view(buf, middle, view, table, focus, &self.style, &mut ());
    }

    /// Opens the MIDI inputs.
    pub fn listen(&mut self) {
        self.controllers.listen();
    }

    /// Applies the control changes arrived since the last frame.
    pub fn controllers(&mut self, setter: &ParamSetter) {
        self.controllers.frame(&self.table.access(setter));
    }

    /// A key; `true` to leave.
    pub fn key(&mut self, key: KeyEvent, setter: &ParamSetter) -> bool {
        let shift = key.modifiers.contains(KeyModifiers::SHIFT);
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Esc => return true,
            KeyCode::Char('c') if control => return true,
            KeyCode::Tab => self.focus.next_slot(),
            KeyCode::BackTab => self.focus.prev_slot(),
            KeyCode::Down => self.focus.next_item(),
            KeyCode::Up => self.focus.prev_item(),
            KeyCode::Right => self.edit(Edit::Up { fine: shift }, setter),
            KeyCode::Left => self.edit(Edit::Down { fine: shift }, setter),
            // "ù", "*" and "§" are the keys beside "+" of srsynth's default, on
            // an Italian keyboard.
            KeyCode::Char('+') => self.edit(Edit::Up { fine: false }, setter),
            KeyCode::Char('-' | 'ù') => self.edit(Edit::Down { fine: false }, setter),
            KeyCode::Char('*') => self.edit(Edit::Up { fine: true }, setter),
            KeyCode::Char('_' | '§') => self.edit(Edit::Down { fine: true }, setter),
            KeyCode::Enter => self.edit(Edit::Toggle, setter),
            KeyCode::Char('0') => self.edit(Edit::Reset, setter),
            _ => {}
        }
        false
    }

    fn edit(&self, change: Edit, setter: &ParamSetter) {
        let Some(focus) = self.focus.current() else {
            return;
        };
        let params = self.table.access(setter);
        let up = match change {
            Edit::Up { .. } => true,
            Edit::Down { .. } => false,
            _ => return edit(&params, focus, change),
        };
        if !self.named.contains(&focus.param) {
            return edit(&params, focus, change);
        }
        if let Some(value) = self.next_named(focus.param, up) {
            params.set_once(focus.param, value);
        }
    }

    /// The next value with a name. After the last one there is none; from a
    /// position without a name (a group with fewer rhythms, 03/D41-A) both
    /// directions lead to the last one.
    fn next_named(&self, p: ParamRef, up: bool) -> Option<f32> {
        let is_named = |value| self.table.text_of(p, value) != EMPTY_SLOT;
        let start = self.table.normalized(p);
        let up = up && is_named(start);
        let mut value = start;
        loop {
            let next = self.table.step_from(p, value, up, false);
            if next == value || (up && !is_named(next)) {
                return None;
            }
            if is_named(next) {
                return Some(next);
            }
            value = next;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nice_plug::context::gui::{GuiContext, GuiContextInner};
    use srdrums_core::params::RhythmNames;
    use srdrums_core::rhythms::Library;

    /// A host that applies the values at once.
    struct Host;

    impl GuiContextInner for Host {
        fn plugin_api(&self) -> PluginApi {
            PluginApi::Standalone
        }
        fn request_restart(&self) {}
        unsafe fn raw_begin_set_parameter(&self, _: ParamPtr) {}
        unsafe fn raw_set_parameter_normalized(&self, p: ParamPtr, value: f32) {
            // SAFETY: the parameters live as long as the test.
            unsafe { p._internal_set_normalized_value(value) };
        }
        unsafe fn raw_end_set_parameter(&self, _: ParamPtr) {}
        fn get_state(&self) -> PluginState {
            unimplemented!()
        }
        fn set_state(&self, _: PluginState) {}
    }

    fn app() -> App {
        let library = Library::built_in().unwrap();
        let params = Arc::new(DrumsParams::new(Arc::new(RhythmNames::of(&library))));
        App::new(params, MidiQueues::default(), None).unwrap()
    }

    fn screen(app: &App, width: u16, height: u16) -> String {
        let area = Rect::new(0, 0, width, height);
        let mut buf = Buffer::empty(area);
        app.draw(area, &mut buf);
        let line = |y| (0..width).map(|x| buf[(x, y)].symbol()).collect::<String>();
        (0..height).map(line).collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn the_layout_holds_every_parameter_once() {
        let table = NiceParamTable::new(Arc::new(DrumsParams::default())).unwrap();
        let layout = Layout::from_toml(LAYOUT).unwrap();
        assert_eq!(layout.check(&table, &[]), []);
        let mut app = app();
        let mut seen = Vec::new();
        while !seen.contains(&app.focus.current().unwrap().param) {
            seen.push(app.focus.current().unwrap().param);
            app.focus.next_item();
        }
        assert_eq!(seen.len(), DrumsParams::default().param_map().len());
    }

    /// Nothing is hidden on the smallest common terminal.
    #[test]
    fn everything_fits_in_80_columns_and_24_rows() {
        let screen = screen(&app(), 80, 24);
        for text in [
            "Waltz",
            "100.0 BPM",
            "Master",
            "Decay (VR4)",
            "HB",
            "Source",
            "Snare",
            "0.155",
            "0.9",
        ] {
            assert!(screen.contains(text), "{text}\n{screen}");
        }
        assert_eq!(screen.matches("0.0 dB").count(), 7, "\n{screen}");
        assert!(HELP.chars().count() <= 80);
    }

    #[test]
    fn the_keys_change_the_parameters() {
        let mut app = app();
        let gui = GuiContext::new(Arc::new(Host));
        let setter = gui.param_setter();
        let text = |app: &App, id| app.table.text(app.table.get_id(id).unwrap());
        let press = |app: &mut App, code| app.key(KeyEvent::from(code), &setter);

        assert!(!press(&mut app, KeyCode::Enter));
        assert_eq!(text(&app, "seq.on"), "On");
        // Rhythm: never past the last one.
        for _ in 0..3 {
            press(&mut app, KeyCode::Down);
        }
        for _ in 0..40 {
            press(&mut app, KeyCode::Char('+'));
        }
        assert_eq!(text(&app, "seq.rhythm"), "Bossa Nova");
        // The third group has fewer: no rhythm, then its last one.
        press(&mut app, KeyCode::Up);
        press(&mut app, KeyCode::Right);
        press(&mut app, KeyCode::Right);
        assert_eq!(text(&app, "seq.group"), "Hard");
        assert_eq!(text(&app, "seq.rhythm"), EMPTY_SLOT);
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Right);
        assert_eq!(text(&app, "seq.rhythm"), "Sludge Halftime");
        press(&mut app, KeyCode::Left);
        assert_eq!(text(&app, "seq.rhythm"), "Blast Beat");
        press(&mut app, KeyCode::Char('0'));
        assert_eq!(text(&app, "seq.rhythm"), "Punk Rock");

        assert!(press(&mut app, KeyCode::Esc));
    }
}
