# Changelog

All notable changes to this project are documented in this file. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow [Semantic Versioning](https://semver.org/).

## Unreleased

First version, in development: not released, the development tags are pre-release tags. The *Practical Electronics*
(January 1978) drum machine of sr1978drums `v0.1.1` as a CLAP/VST3 plugin and a standalone application.

### Changed

- `srdrums-app` and `srdrums-tui` take the sample rate and the period of the audio output device when
  `--sample-rate` and `--period-size` are not written: a WASAPI device in shared mode accepts only its own, and with
  nice-plug's defaults (48 kHz, 512 frames) the audio did not start. README: a section on the standalone programs.
- `THIRD-PARTY-LICENSES.md`: the licenses of the crates in the programs and the notices of srwdf, written by
  `tools/licenses.py` with cargo-about (`about.toml`), to go with the binaries.
- Levels at the minimum show `Off` (it was `-inf dB`): the voice is muted. `Off` and `-inf` are both accepted as
  text.
- At most 16 rhythm groups of 32 rhythms each (it was 32 of 64): the range of the `Group` and `Rhythm` parameters.
  Automation of group and rhythm written with the earlier ranges points to other values.
- License: MIT OR Apache-2.0, as sr1978drums, srwdf and srutils (`LICENSE-MIT`, `LICENSE-APACHE`, `license` in
  `Cargo.toml`, SPDX line in the source files). README: the dependencies are public repositories.
- sr1978drums `v0.1.1` (it was `v0.1.0`): default VR9, `Snare bal`, at 34 kΩ / 220 kΩ (it was 80 kΩ / 220 kΩ); projects
  saved with the default keep their value.
- `srui` moved to its own repository, srutils, without changes; imported at the tag `v0.1.0-dev.1`.
- Parameter ids in the convention of srutils' `srparams`: `module.name`, `module[i].name` with `i` from 1; the
  modules are the circuits (`pe78tonal[1..=5]` for BD, CL, LB, CD, HB, `pe78noise`), `seq` and `master`. Projects
  saved with the earlier ids lose their parameter values.
- CLAP id `org.simone-pandolfi.srdrums` (it was `org.simone-pandolfi.rs1978drums`): a DAW sees the CLAP as a new
  plugin, and the projects saved with the earlier one do not find it. The VST3 id does not change.
- Parameters as modules, one struct per circuit (`Seq`, `Master`, `Pe78Tonal` × 5, `Pe78Noise`), with
  `#[derive(SrParams)]` of srutils' `srparams`: the ids come from the module and field names (unchanged from the
  previous entry), the code refers to parameters through keys checked by the compiler. In the host, the parameters
  are grouped by module (Sequencer, Master, BD, CL, LB, CD, HB, Noise) and listed module by module.
- The editor finds its parameters by key: the columns are written with the generated keys (a wrong name does not
  compile), resolved once when the editor is created, and each parameter is drawn by srui's `render_param`. No
  `param_map()` and no `unsafe` per frame in the editor; same look.
- The editor is a view of `srui` described by a layout file instead of columns written in the code: two slots,
  Sequencer and Sound; in the second one the mixer stands beside the master, the decay trimmers beside those of the
  noise. Group and rhythm are buttons, only those of the
  library: no more empty positions to go through. Window 780 × 400 (it was 620 × 440).

### Added

- Plugin (CLAP, VST3) and standalone `srdrums-app`, built on nice-plug 0.4.2, nice-plug-egui 0.6.0, egui 0.37.0,
  Rust 1.95. Output stereo (L = R) or mono, no input.
- 18 parameters with stable ids, saved in the DAW project: sequencer (`seq.on`, `seq.group`, `seq.rhythm`;
  `seq.tempo` in the standalone only), master and six stem levels in dB (−60 … +12, smoothed, automatable;
  `master.level`, `pe78tonal[i].level`, `pe78noise.level`), VR4 of the five tonal voices (`pe78tonal[i].vr4`), VR8
  and VR9 (`pe78noise.vr8`, `pe78noise.vr9`; position 0…1, not automatable).
- Editor in three columns (Sequencer, Levels, Trimmers) with the widgets of `srui`: a slider for each parameter, an
  Off/On switch for the sequencer, a light/dark switch (kept while the plugin is loaded, dark at start).
- Editor layout in `plugin/layout.toml`, included in the program; partial override in
  `%APPDATA%\DIY 1978 Drums\layout.toml`, read when the window opens.
- MIDI controllers in `srdrums-app` and `srdrums-tui`: the control changes of `%APPDATA%\DIY 1978 Drums\midi_cc.toml`
  move the parameters, with soft takeover (`srmidi`). All the MIDI inputs are open together, unless `--midi-input`
  chooses one. Nothing changes in a DAW. `tools/srutils.py add` for a new crate
  of srutils.
- `srdrums-tui`: the drum machine in a terminal, with the parameters, the audio and the MIDI of the standalone and the
  views of `srui::tui`. The plugin takes its user interface as a type (`Frontend`); window, ids and sound do not change.
- `srui`: common egui UI crate (pre-study of the library shared with srsynth): Oklch themes, light and dark, derived
  from one accent hue; horizontal slider and two-state switch for any parameter, adapted from srsynth.
- MIDI notes: General MIDI percussion map, gates at the note's sample; partial override in
  `%APPDATA%\DIY 1978 Drums\note_map.toml`.
- Gates of half a 16th note at the current tempo, from the sequencer and from MIDI notes, as the M252/M253 outputs
  (SGS-ATES Technical Note 131, fig. 13); they were 20 ms. Longer maracas and cymbals, the more the slower the tempo.
- Sequencer locked to the DAW's position and tempo, a new rhythm taking over at the end of the cycle. Built-in rhythm
  groups Vintage, Classic, Hard and Test (TOML); overrides and new rhythms in `%APPDATA%\DIY 1978 Drums\rhythms\`.
- Examples `bench` (cost of the audio path) and `render` (rhythm to WAV without a host); test that the audio path
  does not allocate.

### Fixed during development

- Host gestures from the editor: with nice-plug-egui 0.6.0's `ParamSlider`, a click without moving left its gesture
  open and the next slider wrote values outside any gesture (warnings in debug builds); `srui`'s slider does not.
- The window has the background of the theme instead of black, and margins around its contents.
- Light/dark switch: its two texts were swapped, "Light" beside the dark position.
- Rhythm group and rhythm can be dragged slowly (a stepped parameter no longer loses small mouse moves).

### Known issues

- Graphic defects of the hand-made widgets, to be fixed before the release.

### Verified

- Cakewalk Sonar 2026.10 (VST3) on Windows: parameters (all listed for automation),
  project state, notes, sequencer.
- clap-validator 0.4.1: 36 passed, 0 failed.
- pluginval 1.0.4, strictness level 10 with the GUI tests: SUCCESS (with the editor before `srui`).
- With the `srui` editor (2026-12-08): tests, Cakewalk and the standalone on Windows.

