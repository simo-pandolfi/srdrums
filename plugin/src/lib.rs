// srdrums - DIY 1978 Drums
// Copyright (c) 2026 Simone Pandolfi
//
// SPDX-License-Identifier: MIT OR Apache-2.0

//! DIY 1978 Drums as a CLAP/VST3 plugin: the nice-plug container around
//! [`srdrums_core`].
//!
//! Plan 02, steps 2, 3, 3b and 6: the parameters (levels and trimmers,
//! 02/D7-A, 02/D8) drive the engine, an egui editor drawn by srui shows them
//! (`editor`, 03/D39-A), MIDI
//! note-ons hit the trigger lines at their sample within the block, and the
//! sequencer plays the rhythm groups on the DAW's transport (02/D16-A,
//! 02/D19-A) or, in the standalone, on its own tempo (02/D20-A). The note map
//! (02/D14) and the rhythm library (02/D17-A) are built in, with optional
//! overrides read from the user's folder when the plugin is activated.
//!
//! Rules from srsynth (plan 02, AVVIO): no panic and no file access relative
//! to the executable in `default()` or `editor()`; state shared with a GUI is
//! initialised here, not only in the standalone `main`.

#[cfg(feature = "standalone")]
pub mod audio;
pub mod controllers;
pub mod editor;

use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::Arc;

use nice_plug::prelude::*;
use srdrums_core::engine::Engine;
use srdrums_core::notemap::NoteMap;
use srdrums_core::params::{DrumsParams, RhythmNames};
use srdrums_core::rhythms::Library;
use srdrums_core::sequencer::{BlockInput, Sequencer};
use srdrums_core::triggers::GateGenerator;

use controllers::MidiQueues;
use editor::Gui;

/// Name shown to the user.
pub const NAME: &str = "DIY 1978 Drums";

/// Sample rate of the engine built in `default()`, before the host gives its
/// own in `activate()`.
const DEFAULT_SAMPLE_RATE: f64 = 48_000.0;

/// What the user sees of the plugin: the window ([`Gui`]), or the terminal of
/// `srdrums-tui` (03/D11). The sound and the parameters are the same.
pub trait Frontend: Default + Send + 'static {
    type Editor: Editor;

    /// Called once, when the plugin is created: no file access relative to the
    /// executable, nothing that can panic. In the standalone programs the editor
    /// also opens the MIDI inputs, with the notes to `midi`, and applies the
    /// control changes ([`Controllers`](controllers::Controllers)).
    fn editor(&mut self, params: Arc<DrumsParams>, midi: MidiQueues) -> Option<Self::Editor>;
}

/// The plugin.
pub struct Drums<F = Gui> {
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
    /// From and to the MIDI of the standalone programs.
    midi: MidiQueues,
    frontend: F,
}

impl<F: Frontend> Default for Drums<F> {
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
            midi: MidiQueues::default(),
            frontend: F::default(),
        }
    }
}

/// A note, from a DAW or from a MIDI input, hits the trigger line of its
/// instrument.
fn play(note: u8, map: &NoteMap, gates: &mut GateGenerator) {
    if let Some(trigger) = map.trigger(note) {
        gates.hit(trigger);
    }
}

impl<F: Frontend> Plugin for Drums<F> {
    const NAME: &'static str = NAME;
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

    // Note-ons hit the trigger lines; note-offs and velocity are ignored. The
    // standalone wrapper gives the control changes too, whatever is written here
    // (nice-plug 0.4.2); in a DAW they are the DAW's.
    const MIDI_INPUT: MidiConfig = MidiConfig::Basic;

    type Editor = F::Editor;
    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Self::Editor> {
        self.frontend.editor(self.params.clone(), self.midi.clone())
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
        // The gates last half a 16th note at this tempo.
        self.gates.set_tempo(tempo);
        self.sequencer.begin_block(&BlockInput {
            run: p.seq.on.value() && host_playing,
            group: p.seq.group.value().max(0) as usize,
            rhythm: p.seq.rhythm.value().max(0) as usize,
            pos_beats,
            tempo,
            fs,
        });
        // The notes of our own inputs, as nice-plug's standalone wrapper does with
        // its one: at the start of the block.
        if self.standalone {
            for note in self.midi.notes() {
                play(note, &self.note_map, &mut self.gates);
            }
        }
        let mut next_event = context.next_event();
        for (sample, mut frame) in buffer.iter_samples().enumerate() {
            while let Some(event) = next_event {
                if event.timing() > sample as u32 {
                    break;
                }
                // A wildcard key (any key, nice-plug 0.4) hits nothing.
                if let NoteEvent::NoteOn { key, .. } = event
                    && let Some(note) = key.number()
                {
                    play(note, &self.note_map, &mut self.gates);
                }
                if self.standalone {
                    self.midi.send_cc(&event);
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

/// Name of the folder of the user files, under the user's configuration
/// folder.
const USER_FOLDER: &str = "DIY 1978 Drums";

/// The folder of the user files: `%APPDATA%\DIY 1978 Drums` on Windows,
/// under `$XDG_CONFIG_HOME` (or `~/.config`) elsewhere. An absolute path,
/// never relative to the executable (the host's, for a plugin).
pub fn user_folder() -> Option<PathBuf> {
    #[cfg(windows)]
    let base = std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(not(windows))]
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));
    base.map(|b| b.join(USER_FOLDER))
}

/// The note map override, `note_map.toml` in the [`user_folder`].
fn note_map_path() -> Option<PathBuf> {
    user_folder().map(|d| d.join("note_map.toml"))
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

/// The folder of the rhythm overrides: `rhythms` in the [`user_folder`].
fn rhythms_dir() -> Option<PathBuf> {
    user_folder().map(|d| d.join("rhythms"))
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
    // Never change it after the first release: hosts find the plugin in saved
    // projects by this ID (03/D46).
    const CLAP_ID: &'static str = "org.simone-pandolfi.srdrums";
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
    use sr1978drums::machine::Trigger;

    /// The override is read from the user folder; a missing or invalid file
    /// gives the built-in map. One test, because it sets the environment of
    /// the process.
    #[test]
    fn the_override_is_read_from_the_user_folder() {
        let dir = std::env::temp_dir().join(format!("srdrums-test-{}", std::process::id()));
        let file = dir.join(USER_FOLDER).join("note_map.toml");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        // SAFETY: the other tests of this binary read the environment, if at
        // all, through std (`temp_dir`), which takes its own lock.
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
}
