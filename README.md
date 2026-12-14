# DIY 1978 Drums (srdrums)

The drum machine published in *Practical Electronics*, January 1978, as a CLAP/VST3 plugin and a standalone
application, built with nice-plug on the [rs1978drums](https://github.com/simo-pandolfi/rs1978drums) library.

Versions: `CHANGELOG.md`. 18 parameters, saved in the DAW project, in an editor with three columns and a
light/dark switch:

- **Sequencer**: on/off, rhythm group and rhythm (automatable); tempo in the standalone only.
- **Levels**: master and the six stems (bass drum, claves, low bongo, conga, high bongo, noise), automatable.
- **Trimmers**: VR4 of the five tonal voices, VR8, VR9 (saved, not automatable).

MIDI notes play the nine instruments; the sequencer plays the rhythm groups on the DAW's transport. Output: stereo
(L = R) or mono, no input.

## MIDI notes

The built-in map is General MIDI percussion (`core/note_map.toml`). To change it without recompiling, write only the
instruments to change in `%APPDATA%\DIY 1978 Drums\note_map.toml`: see `note_map.example.toml`. The file is read
when the plugin or the standalone is activated; errors go to the log (`NICE_LOG`) and the built-in map is used.

## Rhythms

Built-in groups in `core/rhythms/` (M252AA, Classic, Hard, Test), generated from the rhythm files of rs1978drums by
`tools/json_to_rhythms.py`. In a DAW the sequencer plays when the transport plays and the *Sequencer* switch is on,
at the DAW's tempo, aligned with its position; in the standalone the switch starts and stops it at its own tempo.
A new rhythm takes over at the end of the cycle being played. To change or add rhythms without recompiling, put
override files in `%APPDATA%\DIY 1978 Drums\rhythms\`: see `rhythms.example.toml`.

## Verification

```
cargo test --workspace
cargo run --release -p srdrums-core --example bench
cargo run --release -p srdrums-core --example render -- --list
cargo run --release -p srdrums-core --example render -- --group M252AA --rhythm "Bossa Nova" --out bossa.wav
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
Both validators pass (clap-validator: 36 passed, 0 failed).

## Workspace

| Crate | Contents |
|---|---|
| `core` (`srdrums-core`) | Parameters (`Params`, the single definition) and the engine that drives `rs1978drums::machine::Machine`. Depends on `nice-plug` without default features. |
| `plugin` (`srdrums`) | The nice-plug container: `Plugin`, CLAP and VST3 export, standalone binary `srdrums-app`. |
| `xtask` | `cargo xtask bundle` (nice-plug-xtask). |

## Build

rs1978drums, rswdf and [srutils](https://github.com/simo-pandolfi/srutils) (crates `srui`, the editor widgets and
themes, and `srparams`, the parameter id convention) are private repositories: Cargo fetches them with the git
command line (`.cargo/config.toml`).

### Working on srutils together with the plugin

The crates of srutils come from GitHub, all at the same version: from a commit (`rev`) between milestones, from an
annotated tag `v0.1.0-dev.N` at a milestone. `tools/srutils.py` (Python 3, standard library) keeps the two repositories in step, with srutils in a
folder next to this one:

```
python tools/srutils.py status          checks, changes nothing
python tools/srutils.py local           use ../srutils (the [patch] block of Cargo.toml)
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
