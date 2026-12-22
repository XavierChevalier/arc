//! The distribution of Chromium that the program was built against, and what packages take from it.

use crate::cargo::CHROMIUM_MARK;
use crate::failure::{Failure, Result};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

/// Without these Chromium does not start. More files may come with a new version: they are taken
/// too, by their kind.
const ESSENTIAL: [&str; 5] = [
    "libcef.so",
    "icudtl.dat",
    "resources.pak",
    "v8_context_snapshot.bin",
    SANDBOX,
];
pub(crate) const SANDBOX: &str = "chrome-sandbox";
pub(crate) const LOCALES: &str = "locales";
/// Of the framework around Chromium. Its archives hold it, but it is lost when they are unpacked.
pub(crate) const FRAMEWORK_LICENCE: &str = include_str!("../../packaging/licences/CEF.txt");

#[derive(Clone, Debug)]
pub(crate) struct Chromium {
    root: PathBuf,
}

impl Chromium {
    pub(crate) fn at(root: &Path) -> Self {
        Self {
            root: root.to_owned(),
        }
    }

    pub(crate) fn path(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    /// What Chromium itself is made of.
    pub(crate) fn credits(&self) -> PathBuf {
        self.path("CREDITS.html")
    }

    /// Whether this is an archive of the project, whose checksum was verified when it was
    /// downloaded. Copies made by a system or by hand may only work on the machine they are on.
    pub(crate) fn is_official(&self) -> bool {
        let mark = fs::read(self.path(CHROMIUM_MARK)).unwrap_or_default();
        let mark: Value = serde_json::from_slice(&mark).unwrap_or_default();
        mark["sha1"].as_str().is_some_and(|sum| !sum.is_empty())
    }

    /// The files that go next to the program on Linux, without the directory of languages.
    pub(crate) fn linux_files(&self) -> Result<Vec<String>> {
        let mut names = Vec::new();
        for entry in fs::read_dir(&self.root).map_err(Failure::at(&self.root))? {
            let entry = entry.map_err(Failure::at(&self.root))?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if entry.path().is_file() && is_needed_to_run(&name) {
                names.push(name);
            }
        }
        names.sort();
        match ESSENTIAL
            .iter()
            .find(|name| !names.contains(&(**name).to_owned()))
        {
            Some(name) => Err(Failure::Refused(format!(
                "{} is not a distribution of Chromium for Linux: {name} is missing",
                self.root.display()
            ))),
            None => Ok(names),
        }
    }
}

/// The distribution also holds what is needed to compile programs.
fn is_needed_to_run(name: &str) -> bool {
    let extension = Path::new(name).extension().unwrap_or_default();
    name == SANDBOX
        || is_library(name)
        || extension == "pak"
        || extension == "dat"
        || extension == "bin"
        || (extension == "json" && name != CHROMIUM_MARK)
}

/// `libcef.so`, but also `libvulkan.so.1`.
pub(crate) fn is_library(name: &str) -> bool {
    name.split('.').skip(1).any(|part| part == "so")
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A distribution for Linux whose files hold their own names.
    pub(crate) fn distribution(root: &Path) -> Chromium {
        let more = ["libvulkan.so.1", "vk_swiftshader_icd.json"];
        let tools = ["CREDITS.html", "CMakeLists.txt", CHROMIUM_MARK];
        for name in ESSENTIAL.into_iter().chain(more).chain(tools) {
            fs::write(root.join(name), name).unwrap();
        }
        fs::create_dir(root.join(LOCALES)).unwrap();
        fs::write(root.join("locales/fr.pak"), "fr").unwrap();
        fs::create_dir(root.join("include")).unwrap();
        Chromium::at(root)
    }

    #[test]
    fn packages_take_what_runs_and_leave_what_compiles() {
        let place = tempfile::tempdir().unwrap();
        assert_eq!(
            distribution(place.path()).linux_files().unwrap(),
            [
                "chrome-sandbox",
                "icudtl.dat",
                "libcef.so",
                "libvulkan.so.1",
                "resources.pak",
                "v8_context_snapshot.bin",
                "vk_swiftshader_icd.json",
            ]
        );
    }

    #[test]
    fn an_incomplete_distribution_is_refused() {
        let place = tempfile::tempdir().unwrap();
        let chromium = distribution(place.path());
        fs::remove_file(chromium.path("icudtl.dat")).unwrap();
        let error = chromium.linux_files().unwrap_err();
        assert!(error.to_string().contains("icudtl.dat"), "{error}");
    }

    #[test]
    fn only_an_archive_whose_checksum_is_known_is_official() {
        let place = tempfile::tempdir().unwrap();
        let chromium = Chromium::at(place.path());
        let mark = place.path().join(CHROMIUM_MARK);
        assert!(!chromium.is_official());
        fs::write(&mark, r#"{"name":"cef","sha1":""}"#).unwrap();
        assert!(!chromium.is_official());
        fs::write(&mark, r#"{"name":"cef","sha1":"0a1b"}"#).unwrap();
        assert!(chromium.is_official());
    }
}
