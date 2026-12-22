//! Building the program, and learning from cargo where everything is.

use crate::failure::{Failure, Result, output};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const APPLICATION: &str = "solstice";
/// The crate that finds or downloads Chromium.
const CHROMIUM_CRATE: &str = "cef-dll-sys";
/// Its mark in the directory of a distribution.
pub(crate) const CHROMIUM_MARK: &str = "archive.json";

/// What a build made or found.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Products {
    /// Programs, by name.
    programs: BTreeMap<String, PathBuf>,
    /// Directories where the bindings of Chromium look for its library.
    chromium: Vec<PathBuf>,
}

impl Products {
    pub(crate) fn program(&self, name: &str) -> Result<&Path> {
        self.programs
            .get(name)
            .map(PathBuf::as_path)
            .ok_or_else(|| Failure::Refused(format!("cargo did not build {name}")))
    }

    /// The unpacked distribution of Chromium that the program was built against.
    pub(crate) fn chromium(&self) -> Result<&Path> {
        self.chromium
            .iter()
            .map(PathBuf::as_path)
            .find(|path| path.join(CHROMIUM_MARK).exists())
            .ok_or_else(|| Failure::Refused("cargo does not say where Chromium is".into()))
    }

    fn join(&mut self, other: Self) {
        self.programs.extend(other.programs);
        self.chromium.extend(other.chromium);
    }
}

/// How to build programs of the application.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Build<'a> {
    pub(crate) programs: &'a [&'a str],
    pub(crate) release: bool,
    /// Instructions for the linker, the same for every program.
    pub(crate) linker: &'a [&'a str],
    pub(crate) environment: &'a [(&'a str, &'a str)],
}

pub(crate) fn build(wanted: &Build<'_>) -> Result<Products> {
    let mut products = Products::default();
    for program in wanted.programs {
        let mut cargo = cargo("rustc");
        cargo.args(["--package", APPLICATION, "--bin", program]);
        cargo.arg("--message-format=json-render-diagnostics");
        cargo.envs(wanted.environment.iter().copied());
        if wanted.release {
            cargo.arg("--release");
        }
        cargo.arg("--");
        cargo.args(
            wanted
                .linker
                .iter()
                .map(|word| format!("-Clink-arg={word}")),
        );
        let messages = output(&mut cargo)?;
        products.join(read(&String::from_utf8_lossy(&messages)));
    }
    Ok(products)
}

pub(crate) fn metadata(arguments: &[&str]) -> Result<Value> {
    let mut cargo = cargo("metadata");
    cargo.args(["--format-version", "1"]).args(arguments);
    Ok(serde_json::from_slice(&output(&mut cargo)?)?)
}

fn cargo(task: &str) -> Command {
    let mut command = Command::new(env!("CARGO"));
    command.arg(task).stdin(Stdio::null());
    command
}

/// Reads the messages of cargo, one JSON object per line.
fn read(messages: &str) -> Products {
    let mut products = Products::default();
    for message in messages.lines() {
        let Ok(message) = serde_json::from_str::<Value>(message) else {
            continue;
        };
        match message["reason"].as_str() {
            Some("compiler-artifact") => {
                let name = message["target"]["name"].as_str();
                if let (Some(name), Some(path)) = (name, message["executable"].as_str()) {
                    products.programs.insert(name.to_owned(), path.into());
                }
            }
            Some("build-script-executed") if is_about(&message, CHROMIUM_CRATE) => {
                let paths = message["linked_paths"].as_array().into_iter().flatten();
                let paths = paths.filter_map(Value::as_str);
                products
                    .chromium
                    .extend(paths.map(|path| path.rsplit('=').next().unwrap_or(path).into()));
            }
            _ => {}
        }
    }
    products
}

/// Identifiers look like `registry+https://…#name@version`.
fn is_about(message: &Value, name: &str) -> bool {
    message["package_id"].as_str().is_some_and(|id| {
        id.rsplit('#')
            .next()
            .and_then(|name_and_version| name_and_version.split('@').next())
            == Some(name)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const MESSAGES: &str = r#"
{"reason":"build-script-executed","package_id":"registry+https://index#cef-dll-sys-extra@1.0.0","linked_paths":["native=/wrong"]}
{"reason":"build-script-executed","package_id":"registry+https://index#cef-dll-sys@151.3.0+151.3.16","linked_paths":["native=/opt/cef","native=/build/wrapper"]}
{"reason":"compiler-artifact","target":{"name":"solstice_app"},"executable":null}
{"reason":"compiler-artifact","target":{"name":"solstice"},"executable":"/target/release/solstice"}
words that are not a message
{"reason":"build-finished","success":true}"#;

    #[test]
    fn the_program_and_chromium_are_where_cargo_says() {
        let products = read(MESSAGES);
        assert_eq!(
            products.program("solstice").unwrap(),
            Path::new("/target/release/solstice")
        );
        assert_eq!(
            products.chromium,
            ["/opt/cef", "/build/wrapper"].map(PathBuf::from)
        );
    }

    #[test]
    fn a_program_that_was_not_built_is_named() {
        let error = read(MESSAGES).program("helper").unwrap_err();
        assert!(error.to_string().contains("helper"));
    }

    #[test]
    fn chromium_is_the_directory_that_bears_its_mark() {
        let place = tempfile::tempdir().unwrap();
        let mut products = Products {
            chromium: vec!["/nowhere".into(), place.path().into()],
            ..Products::default()
        };
        assert!(products.chromium().is_err());
        std::fs::write(place.path().join(CHROMIUM_MARK), "{}").unwrap();
        assert_eq!(products.chromium().unwrap(), place.path());
        products.chromium.clear();
        assert!(products.chromium().is_err());
    }
}
