// srdrums - DIY 1978 Drums
// Copyright (c) 2026 Simone Pandolfi
//
// SPDX-License-Identifier: MIT OR Apache-2.0

//! MIDI in the standalone programs (03/D44-C): all the inputs of the computer
//! at once, and the control changes that move the parameters written in the
//! user's `midi_cc.toml`.
//!
//! ```text
//! inputs ──┬─ notes ──────────────► process() ──► trigger lines
//!          └─ control changes ──┐
//! --midi-input ──► process() ───┴─► user interface ──► parameters
//! ```
//!
//! The notes of the inputs reach `process()`, which treats them as those of a
//! DAW. The control changes reach the user interface, window or terminal, which
//! turns them into values at every frame and writes them as it writes those of
//! the mouse. Both ways are queues without locks. With `--midi-input` nice-plug
//! opens that input only, and ours stay closed. In a DAW nothing of this runs:
//! the inputs belong to the DAW.

use std::io::ErrorKind;
use std::path::Path;
use std::sync::Arc;

use crossbeam_queue::ArrayQueue;
use nice_plug::prelude::*;
use srmidi::{CcInput, CcMap, CcMessage};
use srparams::nice::{NiceParamTable, NiceParams};

/// Name of the map file, in the user's folder.
pub const MAP_FILE: &str = "midi_cc.toml";

/// Messages between two frames, or two blocks: a controller sends about a
/// thousand per second at most.
const QUEUE_SIZE: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CcEvent {
    /// The input among those we opened; `None` from nice-plug, that does not
    /// tell it.
    device: Option<usize>,
    /// 1 to 16.
    channel: u8,
    cc: u8,
    /// 0 to 127.
    value: u8,
}

/// The ways between the threads of MIDI, audio and user interface. A copy is the
/// same queues.
#[derive(Debug, Clone)]
pub struct MidiQueues {
    cc: Arc<ArrayQueue<CcEvent>>,
    /// Numbers of the notes played.
    notes: Arc<ArrayQueue<u8>>,
}

impl Default for MidiQueues {
    fn default() -> Self {
        Self {
            cc: Arc::new(ArrayQueue::new(QUEUE_SIZE)),
            notes: Arc::new(ArrayQueue::new(QUEUE_SIZE)),
        }
    }
}

// On the audio thread: no allocation and no lock.
impl MidiQueues {
    /// Hands a control change of nice-plug over to the user interface; other
    /// events are left out. When nobody reads, the oldest ones are lost.
    pub fn send_cc<S>(&self, event: &NoteEvent<S>) {
        if let NoteEvent::MidiCC {
            channel, cc, value, ..
        } = *event
        {
            self.cc.force_push(CcEvent {
                device: None,
                channel: channel + 1,
                cc,
                value: (value * 127.0).round() as u8,
            });
        }
    }

    /// The notes played on our inputs since the last block; at most a queue.
    pub fn notes(&self) -> impl Iterator<Item = u8> + '_ {
        std::iter::from_fn(|| self.notes.pop()).take(QUEUE_SIZE)
    }
}

// On the threads of the MIDI system.
#[cfg(any(feature = "standalone", test))]
impl MidiQueues {
    fn receive(&self, device: usize, message: srmidi::Message) {
        match message {
            srmidi::Message::NoteOn { note, .. } => {
                self.notes.force_push(note);
            }
            // The instruments of the machine end by themselves.
            srmidi::Message::NoteOff { .. } => {}
            srmidi::Message::Cc { channel, cc, value } => {
                self.cc.force_push(CcEvent {
                    device: Some(device),
                    channel,
                    cc,
                    value,
                });
            }
        }
    }
}

/// The controllers of an open user interface.
pub struct Controllers {
    queues: MidiQueues,
    input: CcInput,
    /// Names of our inputs; none if nice-plug has its own.
    devices: Vec<String>,
    /// Open as long as the interface is.
    #[cfg(feature = "standalone")]
    ports: Option<srmidi::ports::MidiPorts>,
}

impl Controllers {
    /// Reads the map, `file`. Never fails: without a file no controller moves
    /// anything, what is wrong in it is logged.
    pub fn open(queues: MidiQueues, table: &NiceParamTable, file: Option<&Path>) -> Self {
        let map = file.map(load_map).unwrap_or_default();
        let (input, unknown) = map.bind(table);
        for id in unknown {
            nice_warn!("controllers: no parameter {id}");
        }
        // Those of before the interface opened.
        while queues.cc.pop().is_some() {}
        Self {
            queues,
            input,
            devices: Vec::new(),
            #[cfg(feature = "standalone")]
            ports: None,
        }
    }

    /// Opens all the MIDI inputs, unless the user chose one for nice-plug. Not
    /// in [`open`](Self::open): a test must not take the inputs of the computer.
    /// One that does not open is logged, the others work.
    #[cfg(feature = "standalone")]
    pub fn listen(&mut self) {
        if std::env::args().any(|arg| is_midi_option(&arg)) {
            nice_log!("MIDI: the input given to nice-plug, only that one");
            return;
        }
        let queues = self.queues.clone();
        let (ports, errors) = srmidi::ports::MidiPorts::open_all(crate::NAME, move |i, message| {
            queues.receive(i, message);
        });
        for name in ports.names() {
            nice_log!("MIDI: input \"{name}\"");
        }
        for e in errors {
            nice_warn!("MIDI: {e}");
        }
        self.devices = ports.names().to_vec();
        self.ports = Some(ports);
    }

    /// No controller moves anything: no need to look often.
    pub fn is_empty(&self) -> bool {
        self.input.is_empty()
    }

    /// Writes the values of the messages arrived; to be called at every frame.
    pub fn frame(&mut self, params: &NiceParams) -> bool {
        let events = std::iter::from_fn(|| self.queues.cc.pop());
        self.input.frame(
            params,
            // At most a queue, if they arrive faster than they are read.
            events.take(QUEUE_SIZE).map(|e| CcMessage {
                device: e
                    .device
                    .and_then(|i| self.devices.get(i))
                    .map(String::as_str),
                channel: e.channel,
                cc: e.cc,
                value: e.value,
            }),
        )
    }
}

/// An option of nice-plug's standalone wrapper that chooses the MIDI input.
#[cfg(any(feature = "standalone", test))]
fn is_midi_option(arg: &str) -> bool {
    let name = arg.split('=').next().unwrap_or(arg);
    name == "--midi-input" || name == "--connect-jack-midi-input"
}

fn load_map(file: &Path) -> CcMap {
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(e) if e.kind() == ErrorKind::NotFound => {
            nice_log!("controllers: no map {}", file.display());
            return CcMap::default();
        }
        Err(e) => {
            nice_warn!("controllers: cannot read {}: {e}", file.display());
            return CcMap::default();
        }
    };
    match CcMap::from_toml(&text) {
        Ok(map) => {
            let n = map.bindings().len();
            nice_log!("controllers: {n} bindings in {}", file.display());
            map
        }
        Err(e) => {
            nice_warn!("controllers: {} ignored: {e}", file.display());
            CcMap::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nice_plug::context::gui::{GuiContext, GuiContextInner};
    use srdrums_core::params::DrumsParams;

    /// The example is a right file, for parameters that exist.
    #[test]
    fn the_example_map_fits_the_parameters() {
        let map = CcMap::from_toml(include_str!("../../midi_cc.example.toml")).unwrap();
        let table = NiceParamTable::new(Arc::new(DrumsParams::default())).unwrap();
        let (_, unknown) = map.bind(&table);
        assert_eq!(unknown, Vec::<String>::new());
        assert_eq!(map.bindings().len(), 8);
    }

    /// Applies the values at once.
    struct Host;

    impl GuiContextInner for Host {
        fn plugin_api(&self) -> PluginApi {
            PluginApi::Standalone
        }
        fn request_restart(&self) {}
        unsafe fn raw_begin_set_parameter(&self, _: ParamPtr) {}
        unsafe fn raw_set_parameter_normalized(&self, p: ParamPtr, value: f32) {
            // SAFETY: the parameters live as long as the test.
            unsafe { p._internal_set_normalized_value(value) };
        }
        unsafe fn raw_end_set_parameter(&self, _: ParamPtr) {}
        fn get_state(&self) -> PluginState {
            unimplemented!()
        }
        fn set_state(&self, _: PluginState) {}
    }

    /// From the event of nice-plug to the parameter, with the example map.
    #[test]
    fn a_knob_moves_its_parameter() {
        let params = Arc::new(DrumsParams::default());
        let table = NiceParamTable::new(params.clone()).unwrap();
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../midi_cc.example.toml");
        let queues = MidiQueues::default();
        let mut controllers = Controllers::open(queues.clone(), &table, Some(&file));
        assert!(!controllers.is_empty());
        let gui = GuiContext::new(Arc::new(Host));
        let setter = gui.param_setter();
        let access = table.access(&setter);

        let bytes = |value: u8| NoteEvent::<()>::from_midi(0, &[0xB0, 70, value]).unwrap();
        for value in 0..=127 {
            queues.send_cc(&bytes(value));
        }
        assert!(controllers.frame(&access));
        let level = &params.pe78tonal[0].level;
        assert_eq!(level.unmodulated_normalized_value(), 1.0);
        assert!(!controllers.frame(&access));

        // Nobody reads for a long time: the last position is not lost.
        for _ in 0..1000 {
            queues.send_cc(&bytes(127));
        }
        queues.send_cc(&bytes(0));
        assert!(controllers.frame(&access));
        assert_eq!(level.unmodulated_normalized_value(), 0.0);
    }

    /// A keyboard and a controller together: the notes to the audio thread, the
    /// control changes to the parameters, only from the device of the map.
    #[test]
    fn two_devices_work_together() {
        let params = Arc::new(DrumsParams::default());
        let table = NiceParamTable::new(params.clone()).unwrap();
        let queues = MidiQueues::default();
        let mut controllers = Controllers::open(queues.clone(), &table, None);
        let map = r#"
            [[cc]]
            device = "LPD8 mk2"
            cc = 70
            param = "seq.on"
        "#;
        controllers.input = CcMap::from_toml(map).unwrap().bind(&table).0;
        controllers.devices = vec!["Digital Piano".into(), "LPD8 mk2".into()];
        let gui = GuiContext::new(Arc::new(Host));
        let setter = gui.param_setter();
        let access = table.access(&setter);
        let play = |device, bytes: &[u8]| {
            queues.receive(device, srmidi::Message::parse(bytes).unwrap());
        };

        play(0, &[0x90, 36, 90]);
        play(0, &[0x80, 36, 0]);
        play(1, &[0x99, 38, 127]);
        assert_eq!(queues.notes().collect::<Vec<_>>(), [36, 38]);
        assert_eq!(queues.notes().next(), None);

        play(0, &[0xB0, 70, 127]);
        assert!(!controllers.frame(&access));
        assert!(!params.seq.on.value());
        play(1, &[0xB0, 70, 127]);
        assert!(controllers.frame(&access));
        assert!(params.seq.on.value());
    }

    #[test]
    fn a_chosen_input_is_recognized() {
        for arg in [
            "--midi-input",
            "--midi-input=LPD8 mk2",
            "--connect-jack-midi-input",
        ] {
            assert!(is_midi_option(arg), "{arg}");
        }
        for arg in ["--midi-output", "LPD8 mk2", "--input-device"] {
            assert!(!is_midi_option(arg), "{arg}");
        }
    }
}
