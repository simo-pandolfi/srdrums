// srdrums - DIY 1978 Drums
// Copyright (c) 2026 Simone Pandolfi

//! DIY 1978 Drums as a CLAP/VST3 plugin: the nice-plug container around
//! [`srdrums_core`].
//!
//! Plan 02, steps 2, 3, 3b and 6: the parameters (levels and trimmers,
//! 02/D7-A, 02/D8) drive the engine, an egui editor with the widgets of srui
//! shows them (02/D24-A, D25-A), MIDI
//! note-ons hit the trigger lines at their sample within the block, and the
//! sequencer plays the rhythm groups on the DAW's transport (02/D16-A,
//! 02/D19-A) or, in the standalone, on its own tempo (02/D20-A). The note map
//! (02/D14) and the rhythm library (02/D17-A) are built in, with optional
//! overrides read from the user's folder when the plugin is activated.
//!
//! Rules from srsynth (plan 02, AVVIO): no panic and no file access relative
//! to the executable in `default()` or `editor()`; state shared with a GUI is
//! initialised here, not only in the standalone `main`.

use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::Arc;

use nice_plug::context::gui::GuiContext;
use nice_plug::editor::dpi::LogicalSize;
use nice_plug::prelude::*;
use nice_plug_egui::{
    EguiEditor, EguiEditorState, EguiNiceSettings, Frame, NiceEguiApp, RepaintNotifier,
    create_egui_editor,
};
use srdrums_core::engine::Engine;
use srdrums_core::notemap::NoteMap;
use srdrums_core::params::{DrumsParams, Master, Pe78Noise, Pe78Tonal, RhythmNames, Seq};
use srdrums_core::rhythms::Library;
use srdrums_core::sequencer::{BlockInput, Sequencer};
use srdrums_core::triggers::GateGenerator;
use srparams::nice::NiceParamTable;
use srparams::{ParamReader, ParamRef, StaticKey};
use srui::egui::param::render_param;
use srui::egui::slot_style::SlotStyle;
use srui::egui::switch::render_bool_switch;
use srui::egui::theme::{Theme, ThemeKind, ThemeRole};
use srui::ui::{ParamItem, ParamRenderType, RenderableLabelMode, WidgetDimension};

/// Sample rate of the engine built in `default()`, before the host gives its
/// own in `activate()`.
const DEFAULT_SAMPLE_RATE: f64 = 48_000.0;

/// Editor window size (logical points): three columns of at most 7
/// parameters.
const EDITOR_SIZE: (f32, f32) = (620.0, 440.0);

/// Width of an editor column, for the slot metrics of srui. The editor draws
/// the labels itself and gives each widget the whole column (the slider
/// alone, `render_slider_horizontal_core`), so only the colors of the style
/// depend on it today.
const COLUMN_WIDTH: f32 = EDITOR_SIZE.0 / EDITOR_COLUMNS.len() as f32;

/// Editor columns: title and parameters, top to bottom, by keys the compiler
/// checks (03/D35-A, D32-A). Hidden parameters (`seq.tempo`) appear in the
/// standalone only (02/D20-A).
const EDITOR_COLUMNS: [(&str, &[ParamItem]); 3] = [
    (
        "Sequencer",
        &[
            ParamItem::new(
                DrumsParams::SEQ.param(Seq::ON),
                ParamRenderType::DoubleSwitch,
            ),
            slider(DrumsParams::SEQ.param(Seq::GROUP)),
            slider(DrumsParams::SEQ.param(Seq::RHYTHM)),
            slider(DrumsParams::SEQ.param(Seq::TEMPO)),
        ],
    ),
    (
        "Levels",
        &[
            slider(DrumsParams::MASTER.param(Master::LEVEL)),
            slider(DrumsParams::PE78TONAL.at(1).param(Pe78Tonal::LEVEL)),
            slider(DrumsParams::PE78TONAL.at(2).param(Pe78Tonal::LEVEL)),
            slider(DrumsParams::PE78TONAL.at(3).param(Pe78Tonal::LEVEL)),
            slider(DrumsParams::PE78TONAL.at(4).param(Pe78Tonal::LEVEL)),
            slider(DrumsParams::PE78TONAL.at(5).param(Pe78Tonal::LEVEL)),
            slider(DrumsParams::PE78NOISE.param(Pe78Noise::LEVEL)),
        ],
    ),
    (
        "Trimmers",
        &[
            slider(DrumsParams::PE78TONAL.at(1).param(Pe78Tonal::VR4)),
            slider(DrumsParams::PE78TONAL.at(2).param(Pe78Tonal::VR4)),
            slider(DrumsParams::PE78TONAL.at(3).param(Pe78Tonal::VR4)),
            slider(DrumsParams::PE78TONAL.at(4).param(Pe78Tonal::VR4)),
            slider(DrumsParams::PE78TONAL.at(5).param(Pe78Tonal::VR4)),
            slider(DrumsParams::PE78NOISE.param(Pe78Noise::VR8)),
            slider(DrumsParams::PE78NOISE.param(Pe78Noise::VR9)),
        ],
    ),
];

/// A parameter of the editor drawn as a horizontal slider.
const fn slider(key: StaticKey) -> ParamItem {
    ParamItem::new(key, ParamRenderType::SliderHorizontal)
}

/// The plugin.
pub struct Drums {
    params: Arc<DrumsParams>,
    engine: Engine,
    gates: GateGenerator,
    /// Read again in `activate()`.
    note_map: NoteMap,
    /// Read again in `activate()`; its names are shared with the
    /// parameters' text.
    library: Library,
    rhythm_names: Arc<RhythmNames>,
    sequencer: Sequencer,
    /// Set in `activate()`: the standalone has no transport of its own
    /// (02/D20-A).
    standalone: bool,
    /// Editor window state. Built in `default()`, so the plugin path and the
    /// standalone share it; no file access, nothing that can panic.
    editor_state: Arc<EguiEditorState>,
}

impl Default for Drums {
    fn default() -> Self {
        // Built-in rhythms only: no file access while the host scans.
        let library = Library::built_in().unwrap_or_default();
        let rhythm_names = Arc::new(RhythmNames::of(&library));
        Self {
            params: Arc::new(DrumsParams::new(rhythm_names.clone())),
            // About 0.1 ms (sandbox): acceptable during the host scan.
            engine: Engine::new(DEFAULT_SAMPLE_RATE),
            gates: GateGenerator::new(DEFAULT_SAMPLE_RATE),
            // Built-in map only: no file access while the host scans.
            note_map: NoteMap::defaults().unwrap_or_else(|_| NoteMap::empty()),
            library,
            rhythm_names,
            sequencer: Sequencer::new(),
            standalone: false,
            editor_state: EguiEditorState::from_size(
                LogicalSize::new(EDITOR_SIZE.0, EDITOR_SIZE.1),
                1.0,
            ),
        }
    }
}

impl Plugin for Drums {
    const NAME: &'static str = "DIY 1978 Drums";
    const VENDOR: &'static str = "Simone Pandolfi";
    const URL: &'static str = env!("CARGO_PKG_REPOSITORY");
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    // Provisional (point 5 of the plan, outputs): stereo bus, mono as an
    // alternative; no audio input.
    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[
        AudioIOLayout {
            main_input_channels: None,
            main_output_channels: NonZeroU32::new(2),
            ..AudioIOLayout::const_default()
        },
        AudioIOLayout {
            main_input_channels: None,
            main_output_channels: NonZeroU32::new(1),
            ..AudioIOLayout::const_default()
        },
    ];

    // Note-ons hit the trigger lines; note-offs and velocity are ignored.
    const MIDI_INPUT: MidiConfig = MidiConfig::Basic;

    type Editor = EguiEditor<DrumsEditor>;
    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Self::Editor> {
        create_egui_editor(
            self.editor_state.clone(),
            RepaintNotifier::new(),
            EguiNiceSettings::default(),
            DrumsEditor::new(self.params.clone())?,
        )
    }

    fn activate(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        context: &mut impl ActivateContext<Self>,
    ) -> bool {
        self.standalone = context.plugin_api() == PluginApi::Standalone;
        // Not on the audio thread: the place for the sample rate (01/D34-A).
        let fs = f64::from(buffer_config.sample_rate);
        if fs != self.engine.sample_rate() {
            self.engine.set_sample_rate(fs);
        }
        self.gates.set_sample_rate(fs);
        self.note_map = load_note_map();
        self.library = load_library();
        self.rhythm_names.set(&self.library);
        self.sequencer.reset();
        true
    }

    fn reset(&mut self) {
        // May run on the audio thread: no allocation (Machine::reset allocates
        // nothing, about 0.05 ms on the sandbox). Provisional, point 6.
        self.engine.reset();
        self.gates.reset();
        self.sequencer.reset();
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        // Trimmers once per block (cheap, applied only when changed); levels
        // per sample through their smoothers; note-ons at their sample.
        self.engine.set_trimmers(&self.params.trimmer_positions());
        let fs = self.engine.sample_rate();
        let p = &self.params;
        let transport = context.transport();
        let (host_playing, pos_beats, tempo) = if self.standalone {
            (true, None, f64::from(p.seq.tempo.value()))
        } else {
            (
                transport.playing,
                transport.pos_beats(),
                transport.tempo.unwrap_or(f64::from(p.seq.tempo.value())),
            )
        };
        self.sequencer.begin_block(&BlockInput {
            run: p.seq.on.value() && host_playing,
            group: p.seq.group.value().max(0) as usize,
            rhythm: p.seq.rhythm.value().max(0) as usize,
            pos_beats,
            tempo,
            fs,
        });
        let mut next_event = context.next_event();
        for (sample, mut frame) in buffer.iter_samples().enumerate() {
            while let Some(event) = next_event {
                if event.timing() > sample as u32 {
                    break;
                }
                // A wildcard key (any key, nice-plug 0.4) hits nothing.
                if let NoteEvent::NoteOn { key, .. } = event
                    && let Some(trigger) = key.number().and_then(|n| self.note_map.trigger(n))
                {
                    self.gates.hit(trigger);
                }
                next_event = context.next_event();
            }
            self.sequencer.tick(&self.library, &mut self.gates);
            let gates = self.gates.tick();
            let levels = self.params.next_levels();
            let v = self.engine.tick(&gates, &levels);
            for s in frame.iter_mut() {
                *s = v;
            }
        }
        ProcessStatus::Normal
    }
}

/// The editor: three columns of parameters, found by key in a
/// `NiceParamTable` and drawn by srui's `render_param` (03/D32-A), written
/// through the host's `GuiContext` (02/D11, D20-A: hidden parameters, i.e.
/// `seq.tempo`, in the standalone only). A switch for the boolean parameter, a
/// slider for the others; a light/dark switch kept in the editor's memory
/// only, dark when the plugin is created (02/D26-C).
pub struct DrumsEditor {
    /// The parameters by key; it keeps them alive.
    table: NiceParamTable,
    /// `EDITOR_COLUMNS` resolved once: title, parameters and how to draw them.
    columns: Vec<(&'static str, Vec<(ParamRef, ParamRenderType)>)>,
    /// Given by `build()` when the window opens, dropped when it closes.
    gui: Option<GuiContext>,
    /// The theme chosen with the switch.
    theme: Theme,
    /// Widget styles of the theme (srui, 03/D23-A).
    style: SlotStyle,
    /// The window's egui context has the theme applied (false after `build()`:
    /// each opening has a new context).
    applied: bool,
}

impl DrumsEditor {
    /// `None` if the ids of `params` are not a valid table (impossible with
    /// `#[derive(SrParams)]`; `tests/params.rs` checks them).
    fn new(params: Arc<DrumsParams>) -> Option<Self> {
        let table = match NiceParamTable::new(params) {
            Ok(table) => table,
            Err(e) => {
                nice_error!("editor: parameter table: {e:?}");
                return None;
            }
        };
        let columns = resolve_columns(&table);
        let theme = Theme::dark();
        Some(Self {
            table,
            columns,
            gui: None,
            style: SlotStyle::from_theme(&theme, COLUMN_WIDTH),
            theme,
            applied: false,
        })
    }

    fn set_theme(&mut self, kind: ThemeKind) {
        self.theme = Theme::from_kind(kind);
        self.style = SlotStyle::from_theme(&self.theme, COLUMN_WIDTH);
        self.applied = false;
    }
}

impl NiceEguiApp for DrumsEditor {
    fn build(
        &mut self,
        _egui_ctx: egui::Context,
        nice_gui_ctx: GuiContext,
        _frame: &mut Frame,
    ) -> Result<(), nice_plug_egui::baseview::HandlerError> {
        self.gui = Some(nice_gui_ctx);
        self.applied = false;
        Ok(())
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut Frame) {
        if !self.applied {
            self.theme.apply(ui.ctx());
            self.applied = true;
        }

        // Title and light/dark switch.
        let mut light = self.theme.kind == ThemeKind::Light;
        ui.horizontal(|ui| {
            ui.heading(Drums::NAME);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                render_bool_switch(
                    ui,
                    &mut light,
                    "Dark",
                    "Light",
                    120.0,
                    &self.style.widgets(ThemeRole::Main).switch,
                    WidgetDimension::Regular,
                );
            });
        });
        let kind = if light {
            ThemeKind::Light
        } else {
            ThemeKind::Dark
        };
        if kind != self.theme.kind {
            self.set_theme(kind);
        }
        ui.separator();

        let Some(gui) = &self.gui else {
            return;
        };
        let setter = gui.param_setter();
        let standalone = gui.plugin_api() == PluginApi::Standalone;
        let widgets = self.style.widgets(ThemeRole::Main);
        let label_color = widgets.slider.label_color;
        let table = &self.table;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.columns(self.columns.len(), |columns| {
                    for (ui, (title, items)) in columns.iter_mut().zip(&self.columns) {
                        ui.strong(*title);
                        ui.add_space(4.0);
                        for &(p, render) in items {
                            if table.is_hidden(p) && !standalone {
                                continue;
                            }
                            ui.label(egui::RichText::new(table.name(p)).color(label_color));
                            let width = ui.available_width();
                            render_param(
                                ui,
                                table,
                                p,
                                render,
                                &setter,
                                widgets,
                                width,
                                WidgetDimension::Regular,
                                RenderableLabelMode::Hidden,
                            );
                            ui.add_space(4.0);
                        }
                    }
                });
            });
    }

    fn editor_closed(&mut self) {
        self.gui = None;
    }
}

/// `EDITOR_COLUMNS` with their keys looked up in `table`; a key not found is
/// logged and left out (impossible while the keys are the generated constants).
fn resolve_columns(
    table: &NiceParamTable,
) -> Vec<(&'static str, Vec<(ParamRef, ParamRenderType)>)> {
    EDITOR_COLUMNS
        .iter()
        .map(|&(title, items)| {
            let refs = items
                .iter()
                .filter_map(|item| {
                    let p = table.get(&item.key.to_key());
                    if p.is_none() {
                        nice_error!("editor: no parameter {}", item.key);
                    }
                    p.map(|p| (p, item.render))
                })
                .collect();
            (title, refs)
        })
        .collect()
}

/// Name of the folder of the user files, under the user's configuration
/// folder.
const USER_FOLDER: &str = "DIY 1978 Drums";

/// The note map override: `%APPDATA%\DIY 1978 Drums\note_map.toml` on
/// Windows, `$XDG_CONFIG_HOME` (or `~/.config`) elsewhere. An absolute path,
/// never relative to the executable (the host's, for a plugin).
fn note_map_path() -> Option<PathBuf> {
    #[cfg(windows)]
    let base = std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(not(windows))]
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));
    base.map(|b| b.join(USER_FOLDER).join("note_map.toml"))
}

/// The built-in map with the user's override, if there is one. Never fails:
/// a missing file gives the built-in map, an unreadable or invalid one gives
/// the built-in map and a warning in the log.
fn load_note_map() -> NoteMap {
    let defaults = match NoteMap::defaults() {
        Ok(map) => map,
        Err(e) => {
            nice_error!("note map: {e}");
            NoteMap::empty()
        }
    };
    let Some(path) = note_map_path() else {
        nice_log!("note map: no user folder, built-in map");
        return defaults;
    };
    match std::fs::read_to_string(&path) {
        Err(e) if e.kind() == ErrorKind::NotFound => {
            nice_log!("note map: no override at {}, built-in map", path.display());
            defaults
        }
        Err(e) => {
            nice_warn!(
                "note map: cannot read {}: {e}; built-in map",
                path.display()
            );
            defaults
        }
        Ok(text) => match NoteMap::with_override(&text) {
            Ok((map, notices)) => {
                for n in notices {
                    nice_log!("note map: {n}");
                }
                nice_log!("note map: override {} applied", path.display());
                map
            }
            Err(e) => {
                nice_warn!("note map: {} rejected: {e}; built-in map", path.display());
                defaults
            }
        },
    }
}

/// The folder of the rhythm overrides: `rhythms` next to the note map.
fn rhythms_dir() -> Option<PathBuf> {
    note_map_path().and_then(|p| p.parent().map(|d| d.join("rhythms")))
}

/// The built-in rhythms with the user's override files (`*.toml` in
/// [`rhythms_dir`], in file name order). Never fails: files that cannot be
/// read or are invalid are skipped with a warning in the log.
fn load_library() -> Library {
    let mut files = Vec::new();
    if let Some(dir) = rhythms_dir() {
        match std::fs::read_dir(&dir) {
            Err(e) if e.kind() == ErrorKind::NotFound => {
                nice_log!("rhythms: no override folder {}", dir.display());
            }
            Err(e) => nice_warn!("rhythms: cannot read {}: {e}", dir.display()),
            Ok(entries) => {
                let mut paths: Vec<PathBuf> = entries
                    .filter_map(|e| e.ok().map(|e| e.path()))
                    .filter(|p| {
                        p.extension()
                            .is_some_and(|x| x.eq_ignore_ascii_case("toml"))
                    })
                    .collect();
                paths.sort();
                for path in paths {
                    match std::fs::read_to_string(&path) {
                        Ok(text) => files.push((path.display().to_string(), text)),
                        Err(e) => nice_warn!("rhythms: cannot read {}: {e}", path.display()),
                    }
                }
            }
        }
    }
    match Library::with_overrides(&files) {
        Ok((lib, notices)) => {
            for n in notices {
                nice_warn!("rhythms: {n}");
            }
            nice_log!(
                "rhythms: {} groups, {} override files",
                lib.groups.len(),
                files.len()
            );
            lib
        }
        Err(e) => {
            nice_error!("rhythms: built-in groups: {e}");
            Library::default()
        }
    }
}

impl ClapPlugin for Drums {
    const CLAP_ID: &'static str = "org.simone-pandolfi.rs1978drums";
    const CLAP_DESCRIPTION: Option<&'static str> =
        Some("The Practical Electronics 1978 drum machine, simulated with wave digital filters");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::Instrument,
        ClapFeature::Drum,
        ClapFeature::DrumMachine,
        ClapFeature::Stereo,
    ];
}

impl Vst3Plugin for Drums {
    // 16 random bytes, generated once on 2026-11-30 (02/D5.3-A). Never change
    // it: hosts find the plugin in saved projects by this ID.
    const VST3_CLASS_ID: [u8; 16] = [
        0x36, 0x68, 0xf3, 0x31, 0xd9, 0x1d, 0x13, 0x06, 0xb0, 0xff, 0x6f, 0xbc, 0x54, 0xc5, 0x0f,
        0x28,
    ];
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] =
        &[Vst3SubCategory::Instrument, Vst3SubCategory::Drum];
}

nice_export_clap!(Drums);
nice_export_vst3!(Drums);

#[cfg(test)]
mod tests {
    use super::*;
    use rs1978drums::machine::Trigger;

    /// The override is read from the user folder; a missing or invalid file
    /// gives the built-in map. One test, because it sets the environment of
    /// the process.
    #[test]
    fn the_override_is_read_from_the_user_folder() {
        let dir = std::env::temp_dir().join(format!("srdrums-test-{}", std::process::id()));
        let file = dir.join(USER_FOLDER).join("note_map.toml");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        // SAFETY: no other thread of this test binary reads the environment.
        unsafe {
            std::env::set_var("APPDATA", &dir);
            std::env::set_var("XDG_CONFIG_HOME", &dir);
        }
        assert_eq!(note_map_path().as_deref(), Some(file.as_path()));

        let _ = std::fs::remove_file(&file);
        assert_eq!(load_note_map().trigger(46), Some(Trigger::Lc));

        std::fs::write(&file, "[pe78]\nlc = [49]\n").unwrap();
        let map = load_note_map();
        assert_eq!(map.trigger(46), None);
        assert_eq!(map.trigger(49), Some(Trigger::Lc));

        std::fs::write(&file, "[pe78]\nlc = [999]\n").unwrap();
        assert_eq!(load_note_map().trigger(46), Some(Trigger::Lc));

        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Every parameter is in exactly one editor column, and every column item
    /// is found in the table.
    #[test]
    fn editor_columns_hold_every_parameter_once() {
        let params = Arc::new(DrumsParams::default());
        let mut ids: Vec<String> = EDITOR_COLUMNS
            .iter()
            .flat_map(|(_, items)| items.iter().map(|item| item.key.to_id()))
            .collect();
        let mut all: Vec<String> = params
            .param_map()
            .into_iter()
            .map(|(id, _, _)| id)
            .collect();
        ids.sort_unstable();
        all.sort_unstable();
        assert_eq!(ids, all);

        let table = NiceParamTable::new(params).unwrap();
        let columns = resolve_columns(&table);
        let found: usize = columns.iter().map(|(_, refs)| refs.len()).sum();
        assert_eq!(found, all.len());
    }
}
