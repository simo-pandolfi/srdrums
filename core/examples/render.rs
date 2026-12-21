// srdrums - DIY 1978 Drums
// Copyright (c) 2026 Simone Pandolfi
//
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Offline render of a rhythm to a WAV file, without a host (02, step 7): the
//! same engine, sequencer and gates as the plugin, so that a change (a
//! parameter, a mix gain, a rhythm) can be heard and compared again and
//! again.
//!
//!     cargo run --release -p srdrums-core --example render -- [options]
//!
//! Options (defaults in brackets):
//!   --group NAME|N       rhythm group [Vintage]
//!   --rhythm NAME|N      rhythm in the group [Bossa Nova]
//!   --tempo BPM          [100]
//!   --cycles N           cycles of the rhythm [4]
//!   --tail S             seconds after the last cycle [1.0]
//!   --fs HZ              sample rate [48000]
//!   --out FILE           output WAV, 32-bit float mono [render.wav]
//!   --level NAME=DB      level of master, bd, cl, lb, cd, hb, noise, in dB
//!                        relative to the 0 dB of the plugin (repeatable)
//!   --trim NAME=POS      trimmer position 0..1: vr4_bd, vr4_cl, vr4_lb,
//!                        vr4_cd, vr4_hb, vr8, vr9 (repeatable)
//!   --rhythms-dir DIR    folder of rhythm override files (*.toml)
//!   --list               list the groups and rhythms and stop

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use srdrums_core::engine::{Engine, Levels, TrimmerPositions};
use srdrums_core::rhythms::Library;
use srdrums_core::sequencer::{BlockInput, Sequencer};
use srdrums_core::triggers::GateGenerator;

const BLOCK: usize = 512;
const LEVELS: [&str; 7] = ["bd", "cl", "lb", "cd", "hb", "noise", "master"];
const TRIMS: [&str; 7] = [
    "vr4_bd", "vr4_cl", "vr4_lb", "vr4_cd", "vr4_hb", "vr8", "vr9",
];

struct Options {
    group: String,
    rhythm: String,
    tempo: f64,
    cycles: usize,
    tail: f64,
    fs: f64,
    out: PathBuf,
    levels: Levels,
    trims: TrimmerPositions,
    rhythms_dir: Option<PathBuf>,
    list: bool,
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("render: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let o = parse(std::env::args().skip(1).collect())?;
    let lib = library(o.rhythms_dir.as_ref())?;
    if o.list {
        for (g, group) in lib.groups.iter().enumerate() {
            println!("{g:2} {}", group.name);
            for (r, rhythm) in group.rhythms.iter().enumerate() {
                println!("     {r:2} {} ({} steps)", rhythm.name, rhythm.steps.len());
            }
        }
        return Ok(());
    }
    let g = find(&o.group, lib.groups.iter().map(|g| g.name.as_str()))
        .ok_or_else(|| format!("no group {:?} (--list)", o.group))?;
    let r = find(
        &o.rhythm,
        lib.groups[g].rhythms.iter().map(|r| r.name.as_str()),
    )
    .ok_or_else(|| {
        format!(
            "no rhythm {:?} in {} (--list)",
            o.rhythm, lib.groups[g].name
        )
    })?;
    let rhythm = &lib.groups[g].rhythms[r];
    let sixteenth = 60.0 / o.tempo / 4.0;
    let n = ((rhythm.steps.len() * o.cycles) as f64 * sixteenth * o.fs + o.tail * o.fs) as usize;

    let mut engine = Engine::new(o.fs);
    engine.set_trimmers(&o.trims);
    let mut gates = GateGenerator::new(o.fs);
    gates.set_tempo(o.tempo);
    let mut seq = Sequencer::new();
    let stop = ((rhythm.steps.len() * o.cycles) as f64 * sixteenth * o.fs) as usize;
    let mut samples = Vec::with_capacity(n);
    for i in 0..n {
        if i % BLOCK == 0 {
            seq.begin_block(&BlockInput {
                run: i < stop,
                group: g,
                rhythm: r,
                pos_beats: None,
                tempo: o.tempo,
                fs: o.fs,
            });
        }
        seq.tick(&lib, &mut gates);
        let gt = gates.tick();
        samples.push(engine.tick(&gt, &o.levels));
    }
    write_wav(&o.out, o.fs as u32, &samples).map_err(|e| format!("{}: {e}", o.out.display()))?;
    let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    let rms = (samples
        .iter()
        .map(|&s| f64::from(s) * f64::from(s))
        .sum::<f64>()
        / n as f64)
        .sqrt();
    println!(
        "{}: {} / {}, {} BPM, {} cycles, {:.2} s at {} Hz; peak {:.3} ({:+.1} dBFS){}, RMS {:.1} dBFS",
        o.out.display(),
        lib.groups[g].name,
        rhythm.name,
        o.tempo,
        o.cycles,
        n as f64 / o.fs,
        o.fs,
        peak,
        20.0 * f64::from(peak).log10(),
        if peak > 1.0 {
            " — above full scale"
        } else {
            ""
        },
        20.0 * rms.log10()
    );
    Ok(())
}

/// Built-in rhythms, with the overrides in `dir` if given.
fn library(dir: Option<&PathBuf>) -> Result<Library, String> {
    let mut files = Vec::new();
    if let Some(dir) = dir {
        let mut paths: Vec<PathBuf> = fs::read_dir(dir)
            .map_err(|e| format!("{}: {e}", dir.display()))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                p.extension()
                    .is_some_and(|x| x.eq_ignore_ascii_case("toml"))
            })
            .collect();
        paths.sort();
        for p in paths {
            let text = fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
            files.push((p.display().to_string(), text));
        }
    }
    let (lib, notices) = Library::with_overrides(&files).map_err(|e| e.to_string())?;
    for n in notices {
        eprintln!("rhythms: {n}");
    }
    Ok(lib)
}

/// Index of `key` in `names`: a number, or a name (case not significant).
fn find<'a>(key: &str, names: impl Iterator<Item = &'a str>) -> Option<usize> {
    let names: Vec<&str> = names.collect();
    match key.parse::<usize>() {
        Ok(i) if i < names.len() => Some(i),
        Ok(_) => None,
        Err(_) => names.iter().position(|n| n.eq_ignore_ascii_case(key)),
    }
}

fn parse(args: Vec<String>) -> Result<Options, String> {
    let mut o = Options {
        group: "Vintage".into(),
        rhythm: "Bossa Nova".into(),
        tempo: 100.0,
        cycles: 4,
        tail: 1.0,
        fs: 48_000.0,
        out: PathBuf::from("render.wav"),
        levels: Levels::UNITY,
        trims: TrimmerPositions::default(),
        rhythms_dir: None,
        list: false,
    };
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        let mut value = || it.next().ok_or_else(|| format!("{a} needs a value"));
        match a.as_str() {
            "--group" => o.group = value()?,
            "--rhythm" => o.rhythm = value()?,
            "--tempo" => o.tempo = number(&value()?, 20.0, 400.0)?,
            "--cycles" => o.cycles = number(&value()?, 1.0, 1000.0)? as usize,
            "--tail" => o.tail = number(&value()?, 0.0, 60.0)?,
            "--fs" => o.fs = number(&value()?, 8000.0, 384_000.0)?,
            "--out" => o.out = PathBuf::from(value()?),
            "--rhythms-dir" => o.rhythms_dir = Some(PathBuf::from(value()?)),
            "--list" => o.list = true,
            "--level" => {
                let (k, v) = pair(&value()?)?;
                let db = number(&v, -120.0, 24.0)?;
                let g = 10f64.powf(db / 20.0) as f32;
                match LEVELS.iter().position(|&n| n == k) {
                    Some(6) => o.levels.master = g,
                    Some(i) => o.levels.stems[i] = g,
                    None => return Err(format!("--level: {k}? ({})", LEVELS.join(", "))),
                }
            }
            "--trim" => {
                let (k, v) = pair(&value()?)?;
                let p = number(&v, 0.0, 1.0)? as f32;
                match TRIMS.iter().position(|&n| n == k) {
                    Some(5) => o.trims.vr8 = p,
                    Some(6) => o.trims.vr9 = p,
                    Some(i) => o.trims.vr4[i] = p,
                    None => return Err(format!("--trim: {k}? ({})", TRIMS.join(", "))),
                }
            }
            _ => {
                return Err(format!(
                    "unknown option {a} (see the head of examples/render.rs)"
                ));
            }
        }
    }
    Ok(o)
}

fn pair(s: &str) -> Result<(String, String), String> {
    s.split_once('=')
        .map(|(k, v)| (k.trim().to_lowercase(), v.trim().to_string()))
        .ok_or_else(|| format!("{s}: expected NAME=VALUE"))
}

fn number(s: &str, min: f64, max: f64) -> Result<f64, String> {
    let x: f64 = s.parse().map_err(|_| format!("{s}: not a number"))?;
    if (min..=max).contains(&x) {
        Ok(x)
    } else {
        Err(format!("{s}: outside {min}..{max}"))
    }
}

/// WAV, IEEE float 32-bit, mono.
fn write_wav(path: &PathBuf, fs: u32, samples: &[f32]) -> std::io::Result<()> {
    let data = (samples.len() * 4) as u32;
    let mut f = std::io::BufWriter::new(fs::File::create(path)?);
    f.write_all(b"RIFF")?;
    f.write_all(&(36 + data).to_le_bytes())?;
    f.write_all(b"WAVEfmt ")?;
    f.write_all(&16u32.to_le_bytes())?;
    f.write_all(&3u16.to_le_bytes())?; // IEEE float
    f.write_all(&1u16.to_le_bytes())?; // mono
    f.write_all(&fs.to_le_bytes())?;
    f.write_all(&(fs * 4).to_le_bytes())?;
    f.write_all(&4u16.to_le_bytes())?;
    f.write_all(&32u16.to_le_bytes())?;
    f.write_all(b"data")?;
    f.write_all(&data.to_le_bytes())?;
    for s in samples {
        f.write_all(&s.to_le_bytes())?;
    }
    f.flush()
}
