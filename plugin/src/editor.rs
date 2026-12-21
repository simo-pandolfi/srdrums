// srdrums - DIY 1978 Drums
// Copyright (c) 2026 Simone Pandolfi
//
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The editor: a title bar with the light/dark switch and, below, the view of
//! srui described by a layout (03/D4-B, D5-A): the slots are arranged by
//! function, sequencer, levels and trimmers (03/D39-A).
//!
//! The layout is `plugin/layout.toml`, included in the program; `layout.toml`
//! in the user's folder changes it (03/D13-A). Both are read when the window
//! opens, so a change to the file shows at the next opening, and never while
//! the host scans the plugin. The parameters are written through the host's
//! `GuiContext` (02/D11).

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use egui::{Margin, RichText, UiBuilder};
use nice_plug::context::gui::GuiContext;
use nice_plug::editor::dpi::LogicalSize;
use nice_plug::prelude::*;
use nice_plug_egui::{
    EguiEditor, EguiEditorState, EguiNiceSettings, Frame, NiceEguiApp, RepaintNotifier,
    create_egui_editor,
};
use srdrums_core::params::{DrumsParams, EMPTY_SLOT};
use srparams::nice::{NiceParam, NiceParamTable};
use srui::egui::segmented::render_segment_grid;
use srui::egui::slot_style::SlotStyle;
use srui::egui::switch::render_bool_switch;
use srui::egui::text::param_choices;
use srui::egui::theme::{Theme, ThemeKind, ThemeRole};
use srui::egui::view::render_view;
use srui::ui::WidgetDimension;
use srui::ui::layout::Layout;
use srui::ui::view::View;

use crate::controllers::{Controllers, MAP_FILE, MidiQueues};
use crate::{Frontend, NAME};

/// Editor window size (logical points).
const EDITOR_SIZE: (f32, f32) = (780.0, 400.0);

/// Height of the title bar (logical points).
const HEADER_HEIGHT: f32 = 40.0;

/// Width of the light/dark switch with its two texts (logical points).
const THEME_SWITCH_WIDTH: f32 = 120.0;

/// Room left under the slots (logical points).
const BOTTOM_MARGIN: f32 = 6.0;

/// Time between two looks at the MIDI controllers.
const CONTROLLERS_FRAME: Duration = Duration::from_millis(16);

/// The window of the plugin and of `srdrums-app`.
pub struct Gui {
    window: Arc<EguiEditorState>,
}

impl Default for Gui {
    fn default() -> Self {
        let size = LogicalSize::new(EDITOR_SIZE.0, EDITOR_SIZE.1);
        Self {
            window: EguiEditorState::from_size(size, 1.0),
        }
    }
}

impl Frontend for Gui {
    type Editor = EguiEditor<DrumsEditor>;

    fn editor(&mut self, params: Arc<DrumsParams>, midi: MidiQueues) -> Option<Self::Editor> {
        create_egui_editor(
            self.window.clone(),
            RepaintNotifier::new(),
            EguiNiceSettings::default(),
            DrumsEditor::new(params, midi)?,
        )
    }
}

/// The layout included in the program.
const LAYOUT: &str = include_str!("../layout.toml");

/// Name of the user's layout file, in the user's folder.
const LAYOUT_FILE: &str = "layout.toml";

/// Custom items of the layout, with the id of their parameter as name: its
/// values that have a name in the rhythm library, as buttons (03/D40). The
/// others are positions with no group or rhythm.
const NAMED_VALUES: [&str; 2] = ["seq.group", "seq.rhythm"];

/// The editor of [`Drums`](crate::Drums).
pub struct DrumsEditor {
    /// The parameters by key; it keeps them alive.
    table: NiceParamTable,
    /// The view of the layout, empty until a window opens.
    view: View,
    /// To and from the MIDI and audio threads.
    midi: MidiQueues,
    /// The MIDI inputs and controllers: in the standalone, while a window is
    /// open.
    controllers: Option<Controllers>,
    /// Given when the window opens, dropped when it closes.
    gui: Option<GuiContext>,
    /// The theme chosen with the switch: dark when the plugin is created, not
    /// saved (02/D26-C).
    theme: Theme,
    /// The window's egui context has the theme applied (false when a window
    /// opens: each opening has a new context).
    applied: bool,
}

impl DrumsEditor {
    /// `None` if the ids of `params` are not a valid table (impossible with
    /// `#[derive(SrParams)]`; `tests/params.rs` checks them).
    fn new(params: Arc<DrumsParams>, midi: MidiQueues) -> Option<Self> {
        let table = match NiceParamTable::new(params) {
            Ok(table) => table,
            Err(e) => {
                nice_error!("editor: parameter table: {e:?}");
                return None;
            }
        };
        Some(Self {
            table,
            view: View::default(),
            midi,
            controllers: None,
            gui: None,
            theme: Theme::dark(),
            applied: false,
        })
    }

    /// A window opens: reads the layout, with the one of the user's `folder` if
    /// there is one. Hidden parameters (`seq.tempo`) are shown, and the MIDI
    /// controllers work, in the standalone only (02/D20-A, 03/D44-C).
    fn open(&mut self, gui: GuiContext, folder: Option<&Path>) {
        let standalone = gui.plugin_api() == PluginApi::Standalone;
        let file = |name| folder.map(|d| d.join(name));
        self.view = load_view(&self.table, file(LAYOUT_FILE).as_deref(), standalone);
        self.controllers = standalone.then(|| {
            let map = file(MAP_FILE);
            Controllers::open(self.midi.clone(), &self.table, map.as_deref())
        });
        self.gui = Some(gui);
        self.applied = false;
    }

    /// One frame of the window.
    fn show(&mut self, ui: &mut egui::Ui) {
        if !self.applied {
            self.theme.apply(ui.ctx());
            self.applied = true;
        }
        let window = ui.max_rect();
        ui.painter().rect_filled(window, 0.0, self.theme.background);

        let (header, mut body) = window.split_top_bottom_at_y(window.top() + HEADER_HEIGHT);
        body.max.y -= BOTTOM_MARGIN;
        let header = header - Margin::symmetric(10, 0);
        ui.scope_builder(UiBuilder::new().max_rect(header), |ui| self.header(ui));

        let Some(gui) = &self.gui else {
            return;
        };
        let setter = gui.param_setter();
        if let Some(controllers) = &mut self.controllers {
            controllers.frame(&self.table.access(&setter));
            // egui draws when the mouse moves: a knob must not wait for it.
            if !controllers.is_empty() {
                ui.ctx().request_repaint_after(CONTROLLERS_FRAME);
            }
        }
        ui.scope_builder(UiBuilder::new().max_rect(body), |ui| {
            let table = &self.table;
            render_view(
                ui,
                &self.view,
                table,
                &setter,
                &self.theme,
                |ui, name, style| {
                    if NAMED_VALUES.contains(&name) {
                        named_values(ui, name, table, &setter, style);
                    }
                },
            );
        });
    }

    /// Title and light/dark switch.
    fn header(&mut self, ui: &mut egui::Ui) {
        let mut light = self.theme.kind == ThemeKind::Light;
        let style = SlotStyle::from_theme(&self.theme, THEME_SWITCH_WIDTH);
        ui.horizontal_centered(|ui| {
            ui.label(
                RichText::new(NAME)
                    .heading()
                    .color(self.theme.slot.text_primary),
            );
            // A place at the right end, filled from left to right: the switch
            // follows the direction of `ui`, and from right to left its two
            // texts would change sides.
            ui.add_space(ui.available_width() - THEME_SWITCH_WIDTH);
            render_bool_switch(
                ui,
                &mut light,
                "Dark",
                "Light",
                THEME_SWITCH_WIDTH,
                &style.widgets(ThemeRole::Main).switch,
                WidgetDimension::Regular,
            );
        });
        let kind = if light {
            ThemeKind::Light
        } else {
            ThemeKind::Dark
        };
        if kind != self.theme.kind {
            self.theme = Theme::from_kind(kind);
            self.applied = false;
        }
    }
}

impl NiceEguiApp for DrumsEditor {
    fn build(
        &mut self,
        _egui_ctx: egui::Context,
        nice_gui_ctx: GuiContext,
        _frame: &mut Frame,
    ) -> Result<(), nice_plug_egui::baseview::HandlerError> {
        self.open(nice_gui_ctx, crate::user_folder().as_deref());
        #[cfg(feature = "standalone")]
        if let Some(controllers) = &mut self.controllers {
            controllers.listen();
        }
        Ok(())
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut Frame) {
        self.show(ui);
        // Black otherwise, where nothing is painted.
        frame.set_clear_color(self.theme.background.into());
    }

    fn editor_closed(&mut self) {
        self.gui = None;
        self.controllers = None;
    }
}

/// The values of parameter `id` that have a name, as buttons as wide as `ui`.
fn named_values(
    ui: &mut egui::Ui,
    id: &str,
    table: &NiceParamTable,
    setter: &ParamSetter,
    style: &SlotStyle,
) {
    let Some(NiceParam::Int(param)) = table.get_id(id).map(|p| table.param(p)) else {
        return;
    };
    let mut choices = param_choices(param);
    choices.retain(|(_, name)| name != EMPTY_SLOT);
    let switch = &style.widgets(ThemeRole::Main).switch;
    let margin = switch.left_margin;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(margin);
        let width = ui.available_width() - margin;
        render_segment_grid(ui, &choices, param, setter, width, switch);
    });
}

/// The start view of the layout. Never fails: what is wrong is logged, and a
/// wrong user file is ignored.
fn load_view(table: &NiceParamTable, file: Option<&Path>, show_hidden: bool) -> View {
    let layout = match Layout::load(LAYOUT, file) {
        Ok((layout, error)) => {
            if let Some(e) = error {
                nice_warn!("layout: user file ignored: {e}");
            }
            layout
        }
        Err(e) => {
            // Impossible: a test reads the included layout.
            nice_error!("layout: {e}");
            return View::default();
        }
    };
    let Some(start) = layout.start_view() else {
        nice_warn!("layout: no view");
        return View::default();
    };
    let (view, issues) = layout.resolve(&start.name, table, show_hidden);
    for issue in issues {
        nice_warn!("layout: {issue}");
    }
    view
}

#[cfg(test)]
mod tests {
    use super::*;
    use nice_plug::context::gui::GuiContextInner;
    use srui::ui::view::Item;

    /// A host that only says which one it is.
    struct Host(PluginApi);

    impl GuiContextInner for Host {
        fn plugin_api(&self) -> PluginApi {
            self.0
        }
        fn request_restart(&self) {}
        unsafe fn raw_begin_set_parameter(&self, _: ParamPtr) {}
        unsafe fn raw_set_parameter_normalized(&self, _: ParamPtr, _: f32) {}
        unsafe fn raw_end_set_parameter(&self, _: ParamPtr) {}
        fn get_state(&self) -> PluginState {
            unimplemented!()
        }
        fn set_state(&self, _: PluginState) {}
    }

    fn editor(api: PluginApi, folder: Option<&Path>) -> DrumsEditor {
        let mut editor =
            DrumsEditor::new(Arc::new(DrumsParams::default()), MidiQueues::default()).unwrap();
        editor.open(GuiContext::new(Arc::new(Host(api))), folder);
        editor
    }

    /// Ids of the parameters in the view, sorted.
    fn shown(editor: &DrumsEditor) -> Vec<String> {
        let ids = all_ids();
        let id_of = |p| {
            let found = ids.iter().find(|id| editor.table.get_id(id) == Some(p));
            found.unwrap().clone()
        };
        let mut ids: Vec<String> = editor
            .view
            .slots()
            .flat_map(|slot| slot.items())
            .filter_map(|item| match item {
                Item::Param(p) => Some(id_of(p.param)),
                Item::Custom(name) => Some(name.clone()),
                _ => None,
            })
            .collect();
        ids.sort_unstable();
        ids
    }

    fn all_ids() -> Vec<String> {
        let mut ids: Vec<String> = DrumsParams::default()
            .param_map()
            .into_iter()
            .map(|(id, _, _)| id)
            .collect();
        ids.sort_unstable();
        ids
    }

    #[test]
    fn the_layout_fits_the_parameters() {
        let table = NiceParamTable::new(Arc::new(DrumsParams::default())).unwrap();
        let issues = Layout::from_toml(LAYOUT)
            .unwrap()
            .check(&table, &NAMED_VALUES);
        assert!(issues.is_empty(), "{issues:?}");
    }

    /// Every parameter once; the hidden tempo in the standalone only.
    #[test]
    fn the_view_holds_every_parameter_once() {
        let all = all_ids();
        assert_eq!(shown(&editor(PluginApi::Standalone, None)), all);
        for api in [PluginApi::Vst3, PluginApi::Clap] {
            let mut host = all.clone();
            host.retain(|id| id != "seq.tempo");
            assert_eq!(shown(&editor(api, None)), host);
        }
    }

    /// The user's file changes one slot; a wrong file is ignored.
    #[test]
    fn the_user_file_changes_the_layout() {
        let dir = std::env::temp_dir().join(format!("srdrums-layout-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join(LAYOUT_FILE);

        std::fs::write(
            &file,
            "[[slots]]\nname = \"sequencer\"\ntitle = \"Mine\"\n\
             items = [{ type = \"Param\", param = \"seq.on\" }]\n",
        )
        .unwrap();
        let mine = editor(PluginApi::Standalone, Some(&dir));
        assert_eq!(mine.view.slots().next().unwrap().title, "Mine");
        assert_eq!(shown(&mine).len(), all_ids().len() - 3);

        std::fs::write(&file, "[[slots]\n").unwrap();
        let wrong = editor(PluginApi::Standalone, Some(&dir));
        assert_eq!(shown(&wrong), all_ids());

        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The window is drawn without panics in both themes.
    #[test]
    fn the_window_is_drawn() {
        let mut editor = editor(PluginApi::Standalone, None);
        for kind in [ThemeKind::Dark, ThemeKind::Light] {
            editor.theme = Theme::from_kind(kind);
            editor.applied = false;
            let ctx = egui::Context::default();
            for _ in 0..3 {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        EDITOR_SIZE.into(),
                    )),
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, |ui| editor.show(ui));
                assert!(!output.shapes.is_empty());
                // No renderer here.
                output.textures_delta.clear();
            }
        }
    }
}
