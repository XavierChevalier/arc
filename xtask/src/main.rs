//! Developer automation. Run `cargo xtask <task>`.
#![allow(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "a command-line tool talks"
)]

mod architecture;
mod archive;
mod bench;
mod cargo;
mod chromium;
mod failure;
mod icons;
mod licences;
mod linux;
mod macos;
mod product;
mod request;
mod sources;
mod tree;

use failure::{Failure, Result};
use icons::Icon;
use request::Request;
use std::env::{self, consts};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

const USAGE: &str = "\
usage: cargo xtask <task>

  architecture                          check what docs/architecture.md says of the crates
  bench [--against <browser>] [--no-sandbox]
                                        measure the browser, beside another one if given
  bundle [--release] [--output <dir>]   build the packages for this system, in dist
  icons [--output <dir>]                draw the icon in every size, in dist/icons
  licences [--output <dir>]             write the licences of the libraries, in dist";

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let outcome = match arguments.split_first() {
        Some((task, options)) => perform(task, options),
        None => Err(Failure::Refused(USAGE.into())),
    };
    match outcome {
        Ok(message) => {
            println!("{message}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn perform(task: &str, options: &[String]) -> Result<String> {
    let request = || Request::parse(options, |name| env::var(name).ok(), now());
    match task {
        "architecture" => check_architecture(),
        "bench" => bench::bench(options),
        "bundle" => bundle(&request()?),
        "icons" => draw_icons(&request()?),
        "licences" => write_licences(&request()?),
        _ => Err(Failure::Refused(USAGE.into())),
    }
}

fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| since.as_secs())
}

fn check_architecture() -> Result<String> {
    let metadata = cargo::metadata(&["--no-deps"])?;
    let mut violations = architecture::violations(&architecture::graph(&metadata));
    let root = Path::new(metadata["workspace_root"].as_str().unwrap_or_default());
    for package in metadata["packages"].as_array().into_iter().flatten() {
        if let (Some(name), Some(manifest)) =
            (package["name"].as_str(), package["manifest_path"].as_str())
        {
            violations.extend(sources::check(name, Path::new(manifest), root)?);
        }
    }
    if violations.is_empty() {
        Ok("architecture: every crate keeps to its place".into())
    } else {
        Err(Failure::Refused(violations.join("\n")))
    }
}

fn bundle(request: &Request) -> Result<String> {
    fs::create_dir_all(&request.output).map_err(Failure::at(&request.output))?;
    let made = match consts::OS {
        "linux" => linux::bundle(request)?,
        "macos" => macos::bundle(request)?,
        other => return Err(Failure::Refused(format!("there is no package for {other}"))),
    };
    let lines = made.iter().map(|path| describe(path));
    Ok(lines.collect::<Result<Vec<_>>>()?.join("\n"))
}

fn draw_icons(request: &Request) -> Result<String> {
    let directory = request.output.join("icons");
    let icons = Icon::of_the_brand()?.every_shape(product::PROGRAM)?;
    icons.write_to(&directory)?;
    Ok(directory.display().to_string())
}

fn write_licences(request: &Request) -> Result<String> {
    let system = match consts::OS {
        "macos" => "apple-darwin",
        _ => "unknown-linux-gnu",
    };
    let document = licences::document(&format!("{}-{system}", consts::ARCH))?;
    fs::create_dir_all(&request.output).map_err(Failure::at(&request.output))?;
    let path = request.output.join("THIRD-PARTY.txt");
    fs::write(&path, document).map_err(Failure::at(&path))?;
    Ok(path.display().to_string())
}

/// A package and its weight.
fn describe(path: &Path) -> Result<String> {
    let megabytes = weight(path)? / 1_000_000;
    Ok(format!("{megabytes:>5} MB  {}", path.display()))
}

fn weight(path: &Path) -> Result<u64> {
    let metadata = fs::symlink_metadata(path).map_err(Failure::at(path))?;
    if !metadata.is_dir() {
        return Ok(metadata.len());
    }
    let entries = fs::read_dir(path).map_err(Failure::at(path))?;
    let paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    paths.iter().map(|path| weight(path)).sum()
}
