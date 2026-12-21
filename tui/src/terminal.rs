// srdrums - DIY 1978 Drums
// Copyright (c) 2026 Simone Pandolfi
//
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The terminal as the editor of the plugin: nice-plug's standalone wrapper
//! asks an editor to run until it closes, whatever it draws on.

use std::io;
use std::sync::Arc;
use std::time::Duration;

use nice_plug::context::gui::GuiContext;
use nice_plug::editor::dpi::NativeSize;
use nice_plug::editor::{EditorHandle, HostMethods, ParentWindowHandle, SpawnedEditor};
use nice_plug::prelude::*;
use ratatui::crossterm::event::{self, Event, KeyEventKind};
use srdrums::Frontend;
use srdrums::controllers::MidiQueues;
use srdrums_core::params::DrumsParams;

use crate::app::App;

/// Longest wait for a key: at every frame the MIDI controllers move the
/// parameters.
const FRAME: Duration = Duration::from_millis(16);

/// The frontend of `srdrums-tui`.
#[derive(Default)]
pub struct Terminal;

impl Frontend for Terminal {
    type Editor = TerminalEditor;

    fn editor(&mut self, params: Arc<DrumsParams>, midi: MidiQueues) -> Option<Self::Editor> {
        Some(TerminalEditor { params, midi })
    }
}

pub struct TerminalEditor {
    params: Arc<DrumsParams>,
    midi: MidiQueues,
}

impl Editor for TerminalEditor {
    type Handle = Handle;

    fn spawn(
        &self,
        _parent: Option<ParentWindowHandle>,
        _wait_for_parent: bool,
        _fallback_scale_factor: Option<f64>,
        gui: GuiContext,
        _host: Option<HostMethods>,
    ) -> Result<SpawnedEditor<Handle>, Box<dyn std::error::Error>> {
        let folder = srdrums::user_folder();
        let mut app = App::new(self.params.clone(), self.midi.clone(), folder.as_deref())?;
        app.listen();
        Ok(SpawnedEditor {
            handle: Handle,
            window: Session { app, gui },
        })
    }

    fn size(&self) -> NativeSize<u32> {
        // There is no window; nobody asks in the standalone.
        NativeSize {
            width: 1,
            height: 1,
        }
    }
}

/// What runs on the main thread.
pub struct Session {
    app: App,
    gui: GuiContext,
}

pub struct Handle;

impl EditorHandle for Handle {
    type Window = Session;
    type Error = io::Error;

    /// Draws and reads the keys until the user leaves. The terminal is given
    /// back also after an error or a panic (`ratatui::try_init`).
    fn run_until_closed(session: Session) -> io::Result<()> {
        let mut terminal = ratatui::try_init()?;
        let result = run(session, &mut terminal);
        ratatui::try_restore()?;
        result
    }

    fn set_parent(&self, _parent: ParentWindowHandle, _window: &Session) -> io::Result<()> {
        Ok(())
    }

    fn show(&self, _window: &Session) -> io::Result<()> {
        Ok(())
    }

    fn hide(&self, _window: &Session) -> io::Result<()> {
        Ok(())
    }

    fn set_size(&self, _new_size: NativeSize<u32>, _window: &Session) -> io::Result<()> {
        Ok(())
    }

    fn host_main_thread_callback(&self, _window: &Session) {}

    // Every frame reads the values again.
    fn param_value_changed(&self, _id: &str, _normalized_value: f32) {}

    fn param_modulation_changed(&self, _id: &str, _modulation_offset: f32) {}
}

fn run(mut session: Session, terminal: &mut ratatui::DefaultTerminal) -> io::Result<()> {
    let setter = session.gui.param_setter();
    loop {
        session.app.controllers(&setter);
        terminal.draw(|frame| session.app.draw(frame.area(), frame.buffer_mut()))?;
        if !event::poll(FRAME)? {
            continue;
        }
        // Every key already there, then a frame. Windows also tells when a key is
        // released.
        loop {
            if let Event::Key(key) = event::read()?
                && key.kind != KeyEventKind::Release
                && session.app.key(key, &setter)
            {
                return Ok(());
            }
            if !event::poll(Duration::ZERO)? {
                break;
            }
        }
    }
}
