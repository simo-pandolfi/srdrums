// srui - common UI for nice-plug plugins
// Copyright (c) 2026 Simone Pandolfi
//
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Prints the colors of the dark and light themes, to compare them between
//! palette versions or with srsynth:
//!
//! ```text
//! cargo run -p srui --example dump_colors
//! ```

use srui::egui::theme::Theme;

fn main() {
    println!("{:#?}\n{:#?}", Theme::dark(), Theme::light());
}
