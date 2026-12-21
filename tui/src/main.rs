// srdrums - DIY 1978 Drums
// Copyright (c) 2026 Simone Pandolfi
//
// SPDX-License-Identifier: MIT OR Apache-2.0

//! DIY 1978 Drums in a terminal: the plugin, with audio and MIDI of nice-plug's
//! standalone wrapper, and a terminal in place of the window (03/D8, D11).
//! `srdrums-tui --help` lists the audio and MIDI options.

mod app;
mod terminal;

use srdrums::Drums;

/// The variable that tells nice-plug where to write its log.
const LOG: &str = "NICE_LOG";

fn main() {
    // On the terminal the log would write over the screen.
    if std::env::var_os(LOG).is_none() {
        let file = std::env::temp_dir().join("srdrums-tui.log");
        // SAFETY: the program has no other thread yet.
        unsafe { std::env::set_var(LOG, file) };
    }
    if !nice_plug::prelude::nice_export_standalone_with_args::<Drums<terminal::Terminal>, _>(
        srdrums::audio::args(),
    ) {
        eprintln!("srdrums-tui stopped with an error: see the log (variable {LOG})");
        std::process::exit(1);
    }
}
