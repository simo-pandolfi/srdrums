// srdrums - DIY 1978 Drums
// Copyright (c) 2026 Simone Pandolfi

//! DIY 1978 Drums as a standalone application (nice-plug standalone wrapper).
//! `srdrums-app --help` lists the audio and MIDI options.

fn main() {
    nice_plug::prelude::nice_export_standalone::<srdrums::Drums>();
}
