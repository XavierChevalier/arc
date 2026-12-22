//! The licences of everything the program is made of, gathered from the sources cargo used.

use crate::cargo;
use crate::failure::{Failure, Result};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

const APPLICATION: &str = "solstice";
const FONT_LICENCE: &str = include_str!("../../assets/fonts/LICENSE-Geist.txt");
/// How files that hold a licence or a notice begin.
const TITLES: [&str; 6] = [
    "LICENSE",
    "LICENCE",
    "COPYING",
    "COPYRIGHT",
    "NOTICE",
    "UNLICENSE",
];
/// Texts for the libraries that forgot theirs, by preference.
const STANDARD: [(&str, &str); 3] = [
    (
        "Apache-2.0",
        include_str!("../../packaging/licences/Apache-2.0.txt"),
    ),
    ("MIT", include_str!("../../packaging/licences/MIT.txt")),
    (
        "MPL-2.0",
        include_str!("../../packaging/licences/MPL-2.0.txt"),
    ),
];
const RULE: &str = "\n----------------------------------------------------------------------\n";

/// A library of somebody else that ends up in the program.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Library {
    name: String,
    version: String,
    /// The licences, as an SPDX expression.
    terms: Option<String>,
    repository: Option<String>,
    directory: PathBuf,
}

impl Library {
    fn title(&self) -> String {
        format!("{} {}", self.name, self.version)
    }
}

/// The document that goes with the packages for a target such as `x86_64-unknown-linux-gnu`.
pub(crate) fn document(target: &str) -> Result<String> {
    let metadata = cargo::metadata(&["--filter-platform", target])?;
    let libraries = libraries(&metadata);
    let texts = libraries
        .iter()
        .map(|library| texts(&library.directory))
        .collect::<Result<Vec<_>>>()?;
    write(&libraries.into_iter().zip(texts).collect::<Vec<_>>())
}

/// Everything the application needs to run, directly or not, that was not written here. Tools
/// needed only to build or to test are left out.
fn libraries(metadata: &Value) -> Vec<Library> {
    let list = |value: &Value| value.as_array().cloned().unwrap_or_default();
    let packages = list(&metadata["packages"]);
    let packages: HashMap<&str, &Value> = packages
        .iter()
        .filter_map(|package| Some((package["id"].as_str()?, package)))
        .collect();
    let nodes = list(&metadata["resolve"]["nodes"]);
    let needs: HashMap<&str, Vec<&str>> = nodes
        .iter()
        .filter_map(|node| Some((node["id"].as_str()?, needs(node))))
        .collect();

    let start = packages
        .iter()
        .find(|(_, package)| package["name"] == APPLICATION);
    let mut waiting: Vec<&str> = start.map(|(id, _)| *id).into_iter().collect();
    let mut seen = BTreeSet::new();
    while let Some(id) = waiting.pop() {
        if seen.insert(id) {
            waiting.extend(needs.get(id).into_iter().flatten());
        }
    }
    let mut libraries: Vec<Library> = seen
        .into_iter()
        .filter_map(|id| library(packages.get(id)?))
        .collect();
    libraries.sort();
    libraries
}

/// What a package needs once built.
fn needs(node: &Value) -> Vec<&str> {
    let dependencies = node["deps"].as_array().into_iter().flatten();
    dependencies
        .filter(|dependency| {
            let mut kinds = dependency["dep_kinds"].as_array().into_iter().flatten();
            kinds.any(|kind| kind["kind"].is_null())
        })
        .filter_map(|dependency| dependency["pkg"].as_str())
        .collect()
}

/// `None` for the packages of this repository, which come from nowhere.
fn library(package: &Value) -> Option<Library> {
    package["source"].as_str()?;
    let text = |key: &str| package[key].as_str().map(str::to_owned);
    Some(Library {
        name: text("name")?,
        version: text("version")?,
        terms: text("license"),
        repository: text("repository"),
        directory: Path::new(package["manifest_path"].as_str()?)
            .parent()?
            .into(),
    })
}

/// The texts of the licences next to the sources of a library.
fn texts(directory: &Path) -> Result<Vec<String>> {
    let entries = fs::read_dir(directory).map_err(Failure::at(directory))?;
    let mut paths = Vec::new();
    for entry in entries {
        let entry = entry.map_err(Failure::at(directory))?;
        let name = entry.file_name().to_string_lossy().to_uppercase();
        if TITLES.iter().any(|title| name.starts_with(title)) {
            paths.push(entry.path());
        }
    }
    paths.sort();
    let mut texts = Vec::new();
    for path in paths {
        if path.is_dir() {
            texts.extend(all_files(&path)?);
        } else {
            texts.push(read(&path)?);
        }
    }
    Ok(texts)
}

fn all_files(directory: &Path) -> Result<Vec<String>> {
    let entries = fs::read_dir(directory).map_err(Failure::at(directory))?;
    let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    paths.sort();
    let files = paths.iter().filter(|path| path.is_file());
    files.map(|path| read(path)).collect()
}

fn read(path: &Path) -> Result<String> {
    let text = fs::read(path).map_err(Failure::at(path))?;
    Ok(tidy(&String::from_utf8_lossy(&text)))
}

/// Spaces at the ends of lines and kinds of line ends make no difference between two licences.
fn tidy(text: &str) -> String {
    let lines: Vec<&str> = text.lines().map(str::trim_end).collect();
    lines.join("\n").trim_matches('\n').to_owned()
}

/// A list of the libraries, then each text once with the libraries it covers.
fn write(libraries: &[(Library, Vec<String>)]) -> Result<String> {
    let mut document = String::from(
        "Software and fonts of others in Solstice\n\n\
         Chromium and the Chromium Embedded Framework have files of their own next to this one:\n\
         CHROMIUM-LICENSE.txt and CHROMIUM-CREDITS.html.\n\n\
         The interface is written in Geist and Geist Mono, whose licence comes first below.\n\n\
         Libraries:\n\n",
    );
    let mut covered: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (library, texts) in libraries {
        let title = library.title();
        let terms = library.terms.as_deref().unwrap_or("see its text below");
        let place = library.repository.as_deref().unwrap_or("crates.io");
        line(&mut document, &format!("{title} - {terms} - {place}"));
        let standard;
        let texts = if texts.is_empty() {
            standard = [standard_text(library)?];
            &standard
        } else {
            texts.as_slice()
        };
        for text in texts {
            covered.entry(text.clone()).or_default().push(title.clone());
        }
    }
    document.push_str(RULE);
    line(&mut document, "Geist, Geist Mono\n");
    line(&mut document, FONT_LICENCE.trim_end());
    for (text, mut titles) in covered {
        titles.dedup();
        document.push_str(RULE);
        line(&mut document, &titles.join(", "));
        line(&mut document, "");
        line(&mut document, &text);
    }
    Ok(document)
}

/// The usual text of one of the licences that a library names.
fn standard_text(library: &Library) -> Result<String> {
    let terms = library.terms.as_deref().unwrap_or_default();
    let named = |name: &str| {
        let is_apart = |character: char| character.is_whitespace() || "()/".contains(character);
        terms.split(is_apart).any(|term| term == name)
    };
    let found = STANDARD.iter().find(|(name, _)| named(name));
    found.map(|(_, text)| tidy(text)).ok_or_else(|| {
        Failure::Refused(format!(
            "{} comes without the text of its licence ({terms})",
            library.title()
        ))
    })
}

fn line(document: &mut String, text: &str) {
    // Writing to a string cannot fail.
    let _ = writeln!(document, "{text}");
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn package(name: &str, source: Option<&str>) -> Value {
        json!({
            "id": name, "name": name, "version": "1.0.0", "source": source, "license": "MIT",
            "repository": "https://example.test/", "manifest_path": format!("/src/{name}/Cargo.toml"),
        })
    }

    fn need(name: &str, kind: Option<&str>) -> Value {
        json!({ "pkg": name, "dep_kinds": [{ "kind": kind }] })
    }

    fn library(name: &str, terms: Option<&str>) -> Library {
        Library {
            name: name.into(),
            version: "1.0.0".into(),
            terms: terms.map(str::to_owned),
            repository: None,
            directory: PathBuf::new(),
        }
    }

    #[test]
    fn only_what_ends_up_in_the_program_is_listed() {
        let index = Some("registry");
        let metadata = json!({
            "packages": [
                package("solstice", None), package("ours", None), package("theirs", index),
                package("deeper", index), package("builder", index), package("checker", index),
                package("stranger", index),
            ],
            "resolve": { "nodes": [
                { "id": "solstice", "deps": [need("ours", None), need("checker", Some("dev"))] },
                { "id": "ours", "deps": [need("theirs", None), need("builder", Some("build"))] },
                { "id": "theirs", "deps": [need("deeper", None), need("ours", None)] },
            ] },
        });
        let names: Vec<_> = libraries(&metadata)
            .into_iter()
            .map(|library| (library.name, library.directory))
            .collect();
        assert_eq!(
            names,
            [
                ("deeper".into(), "/src/deeper".into()),
                ("theirs".into(), "/src/theirs".into())
            ]
        );
    }

    #[test]
    fn a_text_shared_by_two_libraries_is_written_once() {
        let document = write(&[
            (library("one", Some("MIT")), vec!["Do as you wish.".into()]),
            (library("two", Some("MIT")), vec!["Do as you wish.".into()]),
        ])
        .unwrap();
        assert_eq!(document.matches("Do as you wish.").count(), 1);
        assert!(document.contains("one 1.0.0, two 1.0.0\n\nDo as you wish."));
        assert!(document.contains("SIL OPEN FONT LICENSE"), "fonts too");
    }

    #[test]
    fn a_library_that_forgot_its_text_gets_the_usual_one() {
        let document = write(&[
            (library("both", Some("MIT/Apache-2.0")), Vec::new()),
            (library("one", Some("MIT")), Vec::new()),
        ])
        .unwrap();
        let after = |title: &str| document.rsplit_once(title).unwrap().1.trim_start();
        assert!(after("both 1.0.0\n").starts_with("Apache License"));
        assert!(after("one 1.0.0\n").starts_with("MIT License"));
    }

    #[test]
    fn a_library_whose_licence_is_unknown_stops_everything() {
        for terms in [None, Some("Proprietary"), Some("MIT-0")] {
            let error = write(&[(library("mystery", terms), Vec::new())]).unwrap_err();
            assert!(error.to_string().contains("mystery"), "{terms:?}");
        }
    }

    #[test]
    fn licences_are_found_next_to_the_sources_whatever_their_name() {
        let place = tempfile::tempdir().unwrap();
        let file = |name: &str, text: &str| fs::write(place.path().join(name), text).unwrap();
        file("LICENSE-MIT", "mit  \r\nline\r\n");
        file("license.md", "small letters");
        file("Notice", "notice");
        file("lib.rs", "not a licence");
        fs::create_dir(place.path().join("LICENSES")).unwrap();
        file("LICENSES/Zlib.txt", "zlib");
        assert_eq!(
            texts(place.path()).unwrap(),
            ["mit\nline", "zlib", "notice", "small letters"]
        );
    }
}
