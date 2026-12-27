//! `shaders` (WERFESR): what of the game's shaders is ready, and making the rest before the game is started
//! (`larp_gpu::pipeline::offline`). The launcher runs it through `launch.ps1`, so that it sees what a game's start sees.
//!
//! It says what it does in lines of their own: `STEP <name>`, `PROGRESS <made>/<of> <compiled>`, and `STATE <JSON>`, the last
//! of which is how things are at the end.

use std::collections::HashSet;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::Result;
use larp_gpu::pipeline::offline::{self, Known, Look};
use larp_hle::modules::d3d12x;

#[derive(clap::Args)]
pub struct Shaders {
    /// Make what is missing. Without it, only say what there is.
    #[arg(long)]
    prepare: bool,
    /// Make all of it again, whatever is there.
    #[arg(long, requires = "prepare")]
    again: bool,
    /// A packed list of the pipelines the game is known to create, for an install it never ran in.
    #[arg(long, value_name = "FILE")]
    known: Option<PathBuf>,
    /// Stop, keeping what is made, once this file is there.
    #[arg(long, value_name = "FILE")]
    stop: Option<PathBuf>,
    /// Pack this install's own list for `--known`, and do nothing else.
    #[arg(long, value_name = "FILE", conflicts_with = "prepare")]
    pack: Option<PathBuf>,
    /// The game's files, for programs that are not stored yet (the game folder without it).
    paths: Vec<PathBuf>,
}

/// Whose name says that one is at work: the game must not be started meanwhile (`launch.ps1` looks).
const AT_WORK: &str = "Local\\PANDIK-shader";

/// Held until the process ends; `None` if another one is at work.
fn alone() -> Option<()> {
    use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
    let name: Vec<u16> = AT_WORK.encode_utf16().chain([0]).collect();
    // SAFETY: a name that ends with zero; the handle stays open on purpose.
    unsafe {
        let mutex = windows_sys::Win32::System::Threading::CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        (!mutex.is_null() && GetLastError() != ERROR_ALREADY_EXISTS).then_some(())
    }
}

fn line(text: std::fmt::Arguments) {
    println!("{text}");
    let _ = std::io::stdout().flush();
}

pub fn shaders(asked: Shaders) -> Result<()> {
    larp_loader::report_unhandled_crashes();
    let cfg = larp_core::Config::load()?;
    let cache = cfg.cache_subdir("shaders")?;
    if let Some(to) = &asked.pack {
        let list = std::fs::read(cache.with_file_name("pipelines").join("created-pipelines.bin"))?;
        let packed = Known::pack(&list);
        std::fs::write(to, &packed)?;
        line(format_args!("packed {} bytes of {}", packed.len(), list.len()));
        return Ok(());
    }
    d3d12x::use_shader_cache(cache);
    d3d12x::shader_replace::open().map_err(anyhow::Error::msg)?;
    // As a run does: the screen effects it leaves out are part of the programs.
    if let Some(settings) = settings_file(&cfg.data_dir) {
        larp_hle::settings::load(settings);
    }
    let known = match &asked.known {
        Some(path) => match Known::read(path) {
            Ok(known) => Some(known),
            Err(e) => {
                line(format_args!("known list: {} is not used: {e}", path.display()));
                None
            }
        },
        None => None,
    };
    let state = |look: &Look, ended: bool| line(format_args!("STATE {}", json(look, ended)));
    line(format_args!("STEP look"));
    if !asked.prepare {
        state(&offline::look(known.as_ref()).map_err(anyhow::Error::msg)?, true);
        return Ok(());
    }
    anyhow::ensure!(alone().is_some(), "shaders are being prepared by another process already");
    let stopped = || asked.stop.as_deref().is_some_and(Path::exists);
    if let Some(known) = &known {
        let more = offline::take(known)?;
        line(format_args!("known list: {more} pipelines taken from it"));
    }
    let wanted = offline::missing_programs();
    if !wanted.is_empty() {
        line(format_args!("STEP programs"));
        let files: Vec<PathBuf> = super::input_files(&crate::default_paths(asked.paths)?).map(|entry| entry.into_path()).collect();
        let these = (files.len(), files.iter().filter_map(|file| file.metadata().ok()).map(|m| m.len()).sum());
        let nowhere = offline::not_in_the_game(these);
        let mut wanted: HashSet<String> = wanted.into_iter().filter(|hash| !nowhere.contains(hash)).collect();
        let found = if wanted.is_empty() { Vec::new() } else { programs(&files, &mut wanted, stopped)? };
        if !wanted.is_empty() && !stopped() {
            wanted.extend(nowhere);
            offline::keep_not_in_the_game(these, &wanted);
        }
        line(format_args!("programs: {} found in the game's files and stored", offline::keep_programs(&found)?));
    }
    line(format_args!("STEP make"));
    let mut said = Instant::now() - Duration::from_secs(1);
    let (look, ended) = offline::make(asked.again, known.as_ref(), |p| {
        if said.elapsed() >= Duration::from_secs(1) {
            said = Instant::now();
            line(format_args!("PROGRESS {}/{} {}", p.made, p.of, p.compiled));
        }
        !stopped()
    })
    .map_err(anyhow::Error::msg)?;
    state(&look, ended);
    Ok(())
}

/// The title's settings, where a run keeps them (`<data>/<title id>/settings.ini`): there from its first run on. (One that is
/// not there is not written: `larp_hle::settings::load` would.)
fn settings_file(data: &Path) -> Option<PathBuf> {
    Some(data.join("7952987A").join("settings.ini")).filter(|file| file.is_file())
}

/// Those of `wanted`, programs by their hash, that `files` hold. What is left in `wanted` is in none of them.
fn programs(files: &[PathBuf], wanted: &mut HashSet<String>, stopped: impl Fn() -> bool) -> Result<Vec<Vec<u8>>> {
    let of = wanted.len();
    let mut found = Vec::new();
    let mut said = Instant::now();
    for (i, path) in files.iter().enumerate() {
        let read = super::discovery::visit(path, |bytes| {
            if wanted.remove(&blake3::hash(&bytes).to_hex()[..16]) {
                found.push(bytes.into_owned());
            }
            if said.elapsed() >= Duration::from_secs(1) {
                said = Instant::now();
                line(format_args!("FILES {}/{} {}/{of}", i + 1, files.len(), found.len()));
            }
            !wanted.is_empty() && !stopped()
        });
        super::prepare::check_read(path, read)?;
        if wanted.is_empty() || stopped() {
            break;
        }
    }
    Ok(found)
}

fn json(look: &Look, ended: bool) -> String {
    let text = |s: &str| format!("\"{}\"", s.replace(['"', '\\'], ""));
    let or_null = |v: Option<String>| v.unwrap_or_else(|| "null".into());
    let fields = [
        ("state", text(look.verdict().word())),
        ("ended", ended.to_string()),
        ("listed", look.listed.to_string()),
        ("ready", or_null(look.ready.map(|n| n.to_string()))),
        ("missing", look.missing().to_string()),
        ("more_known", look.more_known.to_string()),
        ("without_program", look.without_program.to_string()),
        ("drawn", look.drawn.to_string()),
        ("drawn_missing", look.drawn_missing.to_string()),
        ("refused", look.refused.to_string()),
        ("blobs", look.blobs.to_string()),
        ("adapter", text(&look.adapter)),
        ("driver", text(&look.driver)),
        ("made_with", or_null(look.made_with.as_deref().map(text))),
        ("same_driver", look.same_driver.to_string()),
        ("same_engine", look.same_engine.to_string()),
        ("same_settings", look.same_settings.to_string()),
    ];
    format!("{{{}}}", fields.map(|(key, value)| format!("\"{key}\":{value}")).join(","))
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[test]
    fn the_state_is_one_line_of_json() {
        let look = Look { listed: 3, ready: None, adapter: "A \"card\"".into(), ..Look::default() };
        let said = json(&look, true);
        assert!(said.starts_with("{\"state\":\"nothing\",\"ended\":true,\"listed\":3,\"ready\":null,"), "{said}");
        assert!(said.contains("\"adapter\":\"A card\"") && said.contains("\"made_with\":null") && !said.contains('\n'));
    }

    #[test]
    fn all_again_is_asked_together_with_prepare() {
        let parse = |args: &[&str]| crate::Cli::try_parse_from(["larp", "shaders"].iter().chain(args));
        assert!(parse(&[]).is_ok() && parse(&["--prepare", "--again", "--stop", "x", "--known", "y"]).is_ok());
        assert!(parse(&["--again"]).is_err() && parse(&["--prepare", "--pack", "x"]).is_err());
    }
}
