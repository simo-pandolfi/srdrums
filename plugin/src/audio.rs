// srdrums - DIY 1978 Drums
// Copyright (c) 2026 Simone Pandolfi
//
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Sample rate and period of the standalone programs, from the output device
//! (03/D53).
//!
//! nice-plug's standalone asks the audio backend for 48 kHz and a period of
//! 512 frames unless told otherwise. A WASAPI device in shared mode accepts
//! only its own rate and its own period (cpal 0.18 reports the device period
//! as the only buffer size), typically 480 frames at 48 kHz, so with the
//! defaults the audio does not start. Before nice-plug reads the command
//! line, [`args`] asks cpal for the output device's configuration and adds
//! `--sample-rate` and `--period-size` where the user wrote neither. What the
//! user writes always wins; without an answer from the device nothing is
//! added.

use std::ops::RangeInclusive;

use cpal::traits::{DeviceTrait, HostTrait};

/// Period of nice-plug's standalone when nothing is written.
const NICE_PERIOD: u32 = 512;

/// Configuration of an output device: sample rate and the periods it accepts
/// (`None`: unknown).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceConfig {
    pub sample_rate: u32,
    pub periods: Option<RangeInclusive<u32>>,
}

/// The command line of the program, with `--sample-rate` and `--period-size`
/// added from the output device where missing. Writes one line on stderr
/// when it adds something.
pub fn args() -> Vec<String> {
    let args: Vec<String> = std::env::args().collect();
    let (out, note) = complete(args, output_config);
    if let Some(note) = note {
        eprintln!("{note}");
    }
    out
}

/// The configuration of the output device named `name`, or of the default
/// one, from cpal's default host (WASAPI on Windows, ALSA on Linux).
fn output_config(name: Option<&str>) -> Option<DeviceConfig> {
    let host = cpal::default_host();
    let device = match name {
        Some(name) => host
            .output_devices()
            .ok()?
            .find(|d| d.description().map(|n| n.name() == name).unwrap_or(false))?,
        None => host.default_output_device()?,
    };
    let config = device.default_output_config().ok()?;
    let periods = match config.buffer_size() {
        cpal::SupportedBufferSize::Range { min, max } if min <= max => Some(*min..=*max),
        _ => None,
    };
    Some(DeviceConfig {
        sample_rate: config.sample_rate(),
        periods,
    })
}

/// `args` with the missing values added from `device` (called with the name
/// given by `--output-device`, if any), and a note on what was added. Nothing
/// is asked when both values are written, for `--help`/`--version`, and for
/// the backends that are not cpal's (`jack`, `dummy`, `asio`).
pub fn complete(
    args: Vec<String>,
    device: impl FnOnce(Option<&str>) -> Option<DeviceConfig>,
) -> (Vec<String>, Option<String>) {
    let has_rate = has(&args, "--sample-rate", "-r");
    let has_period = has(&args, "--period-size", "-p");
    let other_backend = value(&args, "--backend", "-b")
        .is_some_and(|b| matches!(b.as_str(), "jack" | "dummy" | "asio"));
    let help = args
        .iter()
        .skip(1)
        .any(|a| matches!(a.as_str(), "-h" | "--help" | "-V" | "--version"));
    if (has_rate && has_period) || other_backend || help {
        return (args, None);
    }
    let name = value(&args, "--output-device", "");
    // An empty name asks nice-plug for the list of devices: leave it alone.
    if name.as_deref() == Some("") {
        return (args, None);
    }
    let Some(config) = device(name.as_deref()) else {
        return (args, None);
    };
    let mut out = args;
    let mut added = Vec::new();
    if !has_rate {
        out.push("--sample-rate".into());
        out.push(config.sample_rate.to_string());
        added.push(format!("sample rate {} Hz", config.sample_rate));
    }
    if !has_period && let Some(range) = &config.periods {
        let period = NICE_PERIOD.clamp(*range.start(), *range.end());
        if period != NICE_PERIOD || !has_rate {
            out.push("--period-size".into());
            out.push(period.to_string());
            added.push(format!("period {period} frames"));
        }
    }
    if added.is_empty() {
        return (out, None);
    }
    let note = format!(
        "audio: {} of the output device (--sample-rate and --period-size change them)",
        added.join(", ")
    );
    (out, Some(note))
}

/// Whether `long` or `short` is on the command line, as `--long VALUE`,
/// `--long=VALUE`, `-s VALUE` or `-sVALUE`.
fn has(args: &[String], long: &str, short: &str) -> bool {
    value(args, long, short).is_some()
}

/// The value of `long` or `short` (`short` empty: none), the last one written.
fn value(args: &[String], long: &str, short: &str) -> Option<String> {
    let mut found = None;
    let mut it = args.iter().skip(1);
    while let Some(a) = it.next() {
        if a == long || (!short.is_empty() && a == short) {
            found = Some(it.next().cloned().unwrap_or_default());
        } else if let Some(v) = a.strip_prefix(long).and_then(|r| r.strip_prefix('=')) {
            found = Some(v.to_string());
        } else if !short.is_empty()
            && let Some(v) = a
                .strip_prefix(short)
                .filter(|v| !v.is_empty() && !a.starts_with("--"))
        {
            found = Some(v.to_string());
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }

    fn wasapi(_: Option<&str>) -> Option<DeviceConfig> {
        Some(DeviceConfig {
            sample_rate: 48000,
            periods: Some(480..=480),
        })
    }

    #[test]
    fn a_shared_wasapi_device_gives_its_rate_and_period() {
        let (out, note) = complete(line("app"), wasapi);
        assert_eq!(out, line("app --sample-rate 48000 --period-size 480"));
        assert!(note.unwrap().contains("period 480"));
    }

    #[test]
    fn what_the_user_writes_wins() {
        let (out, _) = complete(line("app --period-size 960"), wasapi);
        assert_eq!(out, line("app --period-size 960 --sample-rate 48000"));
        let (out, _) = complete(line("app -r 44100"), wasapi);
        assert_eq!(out, line("app -r 44100 --period-size 480"));
        let (out, note) = complete(line("app --sample-rate=44100 -p256"), |_| panic!("asked"));
        assert_eq!(out, line("app --sample-rate=44100 -p256"));
        assert_eq!(note, None);
    }

    #[test]
    fn a_device_that_accepts_512_keeps_nice_plugs_period() {
        let wide = |_: Option<&str>| {
            Some(DeviceConfig {
                sample_rate: 44100,
                periods: Some(64..=4096),
            })
        };
        let (out, _) = complete(line("app"), wide);
        assert_eq!(out, line("app --sample-rate 44100 --period-size 512"));
        let (out, _) = complete(line("app -r 48000"), wide);
        assert_eq!(out, line("app -r 48000"));
    }

    #[test]
    fn the_named_device_is_asked() {
        let mut asked = None;
        let _ = complete(line("app --output-device Speakers"), |n| {
            asked = n.map(String::from);
            None
        });
        assert_eq!(asked.as_deref(), Some("Speakers"));
    }

    #[test]
    fn nothing_is_added_when_it_does_not_apply() {
        for l in [
            "app --help",
            "app -b jack",
            "app --backend dummy",
            "app --midi-input x --output-device",
        ] {
            let (out, note) = complete(line(l), wasapi);
            assert_eq!(out, line(l), "{l}");
            assert_eq!(note, None, "{l}");
        }
        let (out, note) = complete(line("app"), |_| None);
        assert_eq!((out, note), (line("app"), None));
    }
}
