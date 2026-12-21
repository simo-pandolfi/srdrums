// srdrums - DIY 1978 Drums
// Copyright (c) 2026 Simone Pandolfi
//
// SPDX-License-Identifier: MIT OR Apache-2.0

//! DIY 1978 Drums as a standalone application (nice-plug standalone wrapper).
//! `srdrums-app --help` lists the audio and MIDI options.

fn main() {
    nice_plug::prelude::nice_export_standalone_with_args::<srdrums::Drums, _>(
        srdrums::audio::args(),
    );
}
