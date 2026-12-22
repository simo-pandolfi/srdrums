# DIY 1978 Drums (srdrums)

The drum machine published in *Practical Electronics*, January 1978, as a CLAP/VST3 plugin and two standalone
programs, one with a window and one for the terminal.

![The editor of DIY 1978 Drums: the sequencer with the rhythm Metal Gallop of the group Hard](docs/srdrums.png)

The sound is not sampled: it comes from a simulation of the circuit, component by component, with wave digital
filters (WDF). This repository is the instrument around it, built with nice-plug: parameters, editor, sequencer,
MIDI. The rest is in three libraries:

- [sr1978drums](https://github.com/simo-pandolfi/sr1978drums): the circuit of the drum machine, the nine voices and
  the output; the Rust port of the Python model [py78drums](https://github.com/simo-pandolfi/py78drums);
- [srwdf](https://github.com/simo-pandolfi/srwdf): the WDF library, a Rust port of
  [pywdf](https://github.com/gusanthon/pywdf) by Gustav Anthon, itself based on
  [chowdsp_wdf](https://github.com/Chowdhury-DSP/chowdsp_wdf) by Jatin Chowdhury;
- [srutils](https://github.com/simo-pandolfi/srutils): the editor widgets and views, the parameter keys and the MIDI
  controllers, shared with other projects.

Versions: `CHANGELOG.md`. 18 parameters, saved in the DAW project, in an editor with two slots and a light/dark
switch:

- **Sequencer**: on/off, rhythm group and rhythm, a button for each one of the library (automatable); tempo in
  the standalone only.
- **Sound**, levels: the six stems (bass drum, claves, low bongo, conga, high bongo, noise) and master, automatable.
- **Sound**, trimmers (saved, not automatable): decay of the five tonal voices (VR4); level of the noise source, before
  the noise voices (VR8); snare against cymbals and maracas (VR9).

MIDI notes play the nine instruments; the sequencer plays the rhythm groups on the DAW's transport. Output: stereo
(L = R) or mono, no input.

## Editor layout

The slots are described by `plugin/layout.toml`, included in the program. The optional file
`%APPDATA%\DIY 1978 Drums\layout.toml` (`$XDG_CONFIG_HOME` or `~/.config` elsewhere), in the same format, changes it:
a slot replaces the one with the same name or is added; views, if there are any, replace all of them. The file is
read when the editor window opens. A wrong file is ignored with a warning in the log; a parameter that does not
exist is left out. The items `{ type = "Custom", name = "seq.group" }` and `"seq.rhythm"` are the buttons of the
groups and of the rhythms. For example, only the decay of the first two voices, as sliders:

```toml
[[slots]]
name = "sound"
title = "Decay"
items = [
  { type = "Param", param = "pe78tonal[1].vr4", render = "SliderHorizontal", label = "BD" },
  { type = "Param", param = "pe78tonal[2].vr4", render = "SliderHorizontal", label = "CL" },
]
```

## Standalone programs

`srdrums-app` opens the editor in a window, `srdrums-tui` in the terminal (next section). Start them from cmd.exe; no
option is needed:

```
srdrums-app
srdrums-app --help                       all the options (the same for srdrums-tui)
srdrums-app --output-device ""           lists the audio outputs
srdrums-app --output-device "NAME"       another output
srdrums-app --midi-input ""              lists the MIDI inputs
srdrums-app --sample-rate 44100 --period-size 441
```

- **Audio**: the default output of Windows, at the sample rate and period of the device, read from it at the start (in
  shared mode WASAPI accepts only those). The first line, `audio: ...`, says what was chosen; `--sample-rate` and
  `--period-size` change it.
- **MIDI**: all the inputs connected at the start, so the message of nice-plug about `--midi-input` can be ignored
  (see *MIDI inputs and controllers*). The names of the inputs opened are in the log.
- **Log**: `srdrums-app` writes it in the cmd.exe window, `srdrums-tui` in the file `srdrums-tui.log` of the temporary
  folder; the variable `NICE_LOG` changes it.
- **User files**: in `%APPDATA%\DIY 1978 Drums`, see the `*.example.toml` files.

## In a terminal

```
cargo run --release -p srdrums-tui
cargo run --release -p srdrums-tui -- --help      audio and MIDI options, those of srdrums-app
```

| Key | |
|---|---|
| Tab, Shift+Tab | next and previous slot |
| ↑ ↓ | parameter |
| ← →, or + and - | value; with Shift a smaller step (also `*` and `_`) |
| Enter | on/off |
| 0 | default value |
| Esc, Ctrl+C | quit |

80 columns and 24 rows are enough. The layout is `tui/layout.toml`, changed by the optional file `layout_tui.toml` in
the user's folder, with the rules of `layout.toml`. The log is in the file `srdrums-tui.log` of the temporary folder,
or where the variable `NICE_LOG` says.

## MIDI notes

The built-in map is General MIDI percussion (`core/note_map.toml`). To change it without recompiling, write only the
instruments to change in `%APPDATA%\DIY 1978 Drums\note_map.toml`: see `note_map.example.toml`. The file is read
when the plugin or the standalone is activated; errors go to the log (`NICE_LOG`) and the built-in map is used.

## MIDI inputs and controllers

In a DAW, assign the knobs of a controller to the parameters with the DAW. In the programs without one, `srdrums-app`
and `srdrums-tui`, write the map from the control changes to the parameters in
`%APPDATA%\DIY 1978 Drums\midi_cc.toml`: see `midi_cc.example.toml`, made for the 8 knobs of an Akai LPD8 mk2. A knob
moves its parameter only after reaching its value. The file is read when the program starts; errors go to the log.

These programs open all the MIDI inputs connected when they start, so that a keyboard and a controller work together;
their names are in the log, for `device` in the map. On Windows an input taken by another program, such as a DAW, is
usually not available: it is logged and left out. With `--midi-input "NAME"` only that input is open, by nice-plug.

## Rhythms

Built-in groups in `core/rhythms/`: Vintage, standard rhythm patterns of the home-organ repertoire of the 1970s
(waltz, tango, bossa nova, …) written as step sequences; Classic, Hard and Test, generated from the rhythm file of
sr1978drums by `tools/json_to_rhythms.py`. In a DAW the sequencer plays when the transport plays and the *Sequencer*
switch is on, at the DAW's tempo, aligned with its position; in the standalone the switch starts and stops it at its
own tempo. A new rhythm takes over at the end of the cycle being played. To change or add rhythms without recompiling,
put override files in `%APPDATA%\DIY 1978 Drums\rhythms\`: see `rhythms.example.toml`.

## Verification

```
cargo test --workspace
cargo run --release -p srdrums-core --example bench
cargo run --release -p srdrums-core --example render -- --list
cargo run --release -p srdrums-core --example render -- --group Vintage --rhythm "Bossa Nova" --out bossa.wav
```

`bench` measures the audio path (engine, sequencer, gates) with the busiest built-in rhythm; `render` writes a
rhythm to a 32-bit float WAV without a host, with `--tempo`, `--cycles`, `--level NAME=DB`, `--trim NAME=POS`,
`--rhythms-dir DIR` (see the head of `core/examples/render.rs`). `plugin/tests/no_alloc.rs` runs the audio path
inside nice-plug's allocation guard.

Validators: [clap-validator](https://github.com/free-audio/clap-validator) 0.4.1 and
[pluginval](https://github.com/Tracktion/pluginval) 1.0.4.

```
clap-validator validate "target\bundled\DIY 1978 Drums.clap"
pluginval --strictness-level 10 --validate-in-process --validate "target\bundled\DIY 1978 Drums.vst3"
```

Built on nice-plug 0.4.2, nice-plug-egui 0.6.0, egui 0.37.0, palette 0.7.7, Rust 1.95 (`rust-toolchain.toml`).
Both validators pass: on Windows clap-validator gives 35 passed, 0 failed, 9 skipped; pluginval succeeds at
strictness level 10.

## Workspace

| Crate | Contents |
|---|---|
| `core` (`srdrums-core`) | Parameters (`Params`, the single definition) and the engine that drives `sr1978drums::machine::Machine`. Depends on `nice-plug` without default features. |
| `plugin` (`srdrums`) | The nice-plug container: `Plugin`, CLAP and VST3 export, standalone binary `srdrums-app`. |
| `tui` (`srdrums-tui`) | The same plugin in a terminal, with audio and MIDI of nice-plug's standalone wrapper. |
| `xtask` | `cargo xtask bundle` (nice-plug-xtask). |

## Build

Cargo fetches the dependencies from crates.io and from three public repositories on GitHub:
[sr1978drums](https://github.com/simo-pandolfi/sr1978drums), with [srwdf](https://github.com/simo-pandolfi/srwdf), and
[srutils](https://github.com/simo-pandolfi/srutils) (crates `srui`, the editor widgets and themes, `srparams`, the
parameter id convention, and `srmidi`, the MIDI controllers).

### Release

```
python tools/release.py
```

It checks that everything is committed, runs the tests, checks `THIRD-PARTY-LICENSES.md` (`tools/licenses.py`), makes
the bundles and the two programs and writes `target\release-archive\DIY-1978-Drums-VERSION-windows-x64.zip`. Then tag
the commit (`git tag -a vVERSION`) and attach the archive to the GitHub release.

### Working on srutils together with the plugin

The crates of srutils come from GitHub, all at the same version: from a commit (`rev`) between milestones, from an
annotated tag `v0.1.0-dev.N` at a milestone. `tools/srutils.py` (Python 3, standard library) keeps the two repositories in step, with srutils in a
folder next to this one:

```
python tools/srutils.py status          checks, changes nothing
python tools/srutils.py local           use ../srutils (the [patch] block of Cargo.toml)
python tools/srutils.py add CRATE       use another crate of srutils
python tools/srutils.py pin             srutils committed and pushed -> rev of its HEAD, tests
python tools/srutils.py pin --tag v0.1.0-dev.N    the same at a milestone (annotated tag, pushed)
```

The sequence:

1. `local`, then change srutils and srdrums until both work (`cargo test --workspace` in each, checks by hand).
2. In srutils: commit and push (at a milestone also `git tag -a v0.1.0-dev.N` and `git push origin v0.1.0-dev.N`).
3. `pin` (or `pin --tag v0.1.0-dev.N`): it stops if srutils is not committed, pushed or tested, and restores
   `Cargo.toml` and `Cargo.lock` if srdrums does not build or pass its tests.
4. Commit srdrums with the commands `pin` prints. Never commit srdrums while the `[patch]` block is active:
   `status` says so.

```
cargo test --workspace
cargo xtask bundle srdrums --release
rem if the alias is not found:
cargo run --package xtask --release -- bundle srdrums --release
cargo build --release -p srdrums --features standalone --bin srdrums-app
```

The bundles are in `target\bundled` (`DIY 1978 Drums.vst3`, `DIY 1978 Drums.clap`); the standalone is
`target\release\srdrums-app.exe`; with WASAPI start it with the device period, for example
`srdrums-app --period-size 480` (10 ms at 48 kHz). Make the bundles without the `standalone` feature: with it, the
standalone dependencies are compiled into the plugin library too.

## AI assistance

This project was developed with the help of Claude (Anthropic), an AI
assistant. The author directed the design choices; correctness relies on the
tests (including the host gestures of the editor and the audio path without
allocations), on clap-validator and pluginval, and on the checks in Cakewalk,
REAPER and the standalone programs listed in `CHANGELOG.md`.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option.

The programs contain srwdf, through sr1978drums, which derives from works under the MIT and BSD 3-Clause licenses,
and about 200 other crates. Their licenses and the notices of srwdf's
[ATTRIBUTION.md](https://github.com/simo-pandolfi/srwdf/blob/v0.1.0/ATTRIBUTION.md) are in
[THIRD-PARTY-LICENSES.md](THIRD-PARTY-LICENSES.md), which must accompany the binaries. Before a release, write it
again from `Cargo.lock` with [cargo-about](https://github.com/EmbarkStudios/cargo-about) (`about.toml`):

```
cargo install cargo-about --locked --features cli
python tools/licenses.py
```
