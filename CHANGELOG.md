# Changelog

All notable changes to this project are documented in this file. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow [Semantic Versioning](https://semver.org/).

## [0.2.0] - 2026-12-25

The noise section sounds different: sr1978drums `v0.2.0` (it was `v0.1.1`). Parameters, their ids and the saved
projects do not change.

### Fixed

- Click at the start of the cymbals after a snare roll, louder at fast tempos (for example Metal Gallop, group Hard).
- Click when the long and the short cymbal start together. The long cymbal, the short cymbal and the maracas now start
  2 ms apart when they fall on the same step or on the same sample.

### Changed

- With the same settings the cymbals and the maracas are about 6 dB louder against the snare; *VR9* changes the
  balance.
- The level of the noise source (*VR8*) has a wider range, and changes the cymbals and the maracas more than the snare.

### Known limits

- From MIDI, a long cymbal that starts a few milliseconds after a short one still clicks.

## [0.1.0] - 2026-12-21

First release: the drum machine of *Practical Electronics*, January 1978, simulated by sr1978drums `v0.1.1` (wave
digital filters, srwdf `v0.1.0`), as a CLAP/VST3 plugin and two standalone programs. Built on nice-plug 0.4.2,
nice-plug-egui 0.6.0, egui 0.37.0 and srutils `v0.1.0-dev.4`, with Rust 1.95.

### Added

- Plugin, CLAP (`org.simone-pandolfi.srdrums`) and VST3: an instrument with no audio input and a stereo (L = R) or mono
  output. The nine instruments of the machine play from MIDI notes and from the built-in sequencer.
- 18 parameters, saved in the DAW project, with ids that stay the same from this version on (`module.name`,
  `module[i].name`):
  - sequencer: `seq.on`, `seq.group` (16 groups), `seq.rhythm` (32 rhythms per group), automatable; `seq.tempo`
    (40–240 BPM) in the standalone programs only;
  - levels in dB, −60 to +12, smoothed and automatable: `master.level`, the five tonal voices
    (`pe78tonal[1..=5].level`: BD, CL, LB, CD, HB) and the noise section (`pe78noise.level`); at the minimum the
    voice is muted and the text is `Off`;
  - trimmers of the circuit, saved but not automatable: decay of the tonal voices (VR4, `pe78tonal[i].vr4`), level of
    the noise source (VR8) and snare against cymbals and maracas (VR9).
- Editor with two slots, Sequencer and Sound, and a light/dark switch. Groups and rhythms are buttons, one for each
  in the library. The layout comes from `plugin/layout.toml`; `%APPDATA%\DIY 1978 Drums\layout.toml` changes it.
- Sequencer locked to the DAW's transport, tempo and position; a new rhythm takes over at the end of the cycle being
  played. Built-in groups Vintage, Classic, Hard and Test; more groups and rhythms in
  `%APPDATA%\DIY 1978 Drums\rhythms\`.
- MIDI notes: General MIDI percussion map; `%APPDATA%\DIY 1978 Drums\note_map.toml` changes it. Gates of half a 16th
  note at the current tempo, as the outputs of the M252/M253 rhythm generators (SGS-ATES Technical Note 131).
- `srdrums-app`, the editor in a window, and `srdrums-tui`, the same in a terminal. They open all the MIDI inputs
  together (a keyboard and a controller), take the sample rate and the period of the audio output device, and move
  the parameters with the knobs of a controller mapped in `%APPDATA%\DIY 1978 Drums\midi_cc.toml`, with soft takeover.
- Examples `bench` (cost of the audio path) and `render` (a rhythm to WAV without a host).
- `THIRD-PARTY-LICENSES.md` with the licenses of the crates in the programs and the notices of srwdf, written by
  `tools/licenses.py`; `tools/release.py` builds the release archive.

### Verified

On Windows 10, with Rust 1.95:

- tests of the workspace, including the audio path without allocations (debug);
- clap-validator 0.4.1: 35 passed, 0 failed, 9 skipped; pluginval 1.0.4 at strictness level 10: SUCCESS;
- Cakewalk Sonar (VST3) and REAPER (CLAP and VST3): notes, sequencer with the transport, loop and tempo changes,
  project state, automation, two instances, offline export at 44.1, 48 and 96 kHz, display scaling at 125 % and 150 %;
- `srdrums-app` and `srdrums-tui` with an Akai LPD8 mk2 and a Yamaha P-115 together, WASAPI.

[0.2.0]: https://github.com/simo-pandolfi/srdrums/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/simo-pandolfi/srdrums/releases/tag/v0.1.0
