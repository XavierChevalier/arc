//! The files of a package, decided before any of them is written: a plan that can be tested, then
//! written to a directory or to an archive.

use crate::failure::{Failure, Result};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub(crate) const PLAIN: u32 = 0o644;
pub(crate) const PROGRAM: u32 = 0o755;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Content {
    /// Copied from there.
    File(PathBuf),
    Bytes(Vec<u8>),
    /// A symbolic link to this path.
    Link(PathBuf),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    pub(crate) content: Content,
    pub(crate) mode: u32,
}

/// Paths are relative and sorted, so that the same content always gives the same archive.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Tree {
    entries: BTreeMap<PathBuf, Entry>,
}

impl Tree {
    pub(crate) fn entries(&self) -> impl Iterator<Item = (&Path, &Entry)> {
        self.entries
            .iter()
            .map(|(path, entry)| (path.as_path(), entry))
    }

    /// Every directory that holds something, parents first.
    pub(crate) fn directories(&self) -> Vec<&Path> {
        let mut directories: Vec<&Path> = self
            .entries
            .keys()
            .flat_map(|path| path.ancestors().skip(1))
            .filter(|path| !path.as_os_str().is_empty())
            .collect();
        directories.sort_unstable();
        directories.dedup();
        directories
    }

    pub(crate) fn file(&mut self, path: impl Into<PathBuf>, source: &Path, mode: u32) {
        self.put(path, Content::File(source.to_owned()), mode);
    }

    pub(crate) fn bytes(&mut self, path: impl Into<PathBuf>, bytes: impl Into<Vec<u8>>) {
        self.put(path, Content::Bytes(bytes.into()), PLAIN);
    }

    pub(crate) fn link(&mut self, path: impl Into<PathBuf>, target: impl Into<PathBuf>) {
        self.put(path, Content::Link(target.into()), 0o777);
    }

    /// Fails for a file that is not there: the name must have changed.
    pub(crate) fn set_mode(&mut self, path: &str, mode: u32) -> Result<()> {
        let entry = self
            .entries
            .get_mut(Path::new(path))
            .ok_or_else(|| Failure::Refused(format!("the package has no {path}")))?;
        entry.mode = mode;
        Ok(())
    }

    fn put(&mut self, path: impl Into<PathBuf>, content: Content, mode: u32) {
        self.entries.insert(path.into(), Entry { content, mode });
    }

    /// Everything below `source`, with its links and its programs.
    pub(crate) fn directory(&mut self, path: &Path, source: &Path) -> Result<()> {
        let at = || Failure::at(source);
        for entry in fs::read_dir(source).map_err(at())? {
            let entry = entry.map_err(at())?;
            let kind = entry.file_type().map_err(at())?;
            let (from, to) = (entry.path(), path.join(entry.file_name()));
            if kind.is_dir() {
                self.directory(&to, &from)?;
            } else if kind.is_symlink() {
                self.link(to, fs::read_link(&from).map_err(Failure::at(&from))?);
            } else {
                let mode = if is_program(&from)? { PROGRAM } else { PLAIN };
                self.file(to, &from, mode);
            }
        }
        Ok(())
    }

    /// The same files, one directory deeper.
    pub(crate) fn below(&self, directory: &str) -> Self {
        let entries = self.entries.iter();
        Self {
            entries: entries
                .map(|(path, entry)| (Path::new(directory).join(path), entry.clone()))
                .collect(),
        }
    }

    /// Writes everything to a directory of its own, whose former content is lost.
    pub(crate) fn write_to(&self, directory: &Path) -> Result<()> {
        if directory.exists() {
            fs::remove_dir_all(directory).map_err(Failure::at(directory))?;
        }
        fs::create_dir_all(directory).map_err(Failure::at(directory))?;
        for inner in self.directories() {
            let inner = directory.join(inner);
            fs::create_dir_all(&inner).map_err(Failure::at(&inner))?;
        }
        for (path, entry) in self.entries() {
            let path = directory.join(path);
            write(&path, entry).map_err(Failure::at(&path))?;
        }
        Ok(())
    }
}

fn write(path: &Path, entry: &Entry) -> std::io::Result<()> {
    match &entry.content {
        Content::File(source) => fs::copy(source, path).map(|_| ())?,
        Content::Bytes(bytes) => fs::write(path, bytes)?,
        Content::Link(target) => return std::os::unix::fs::symlink(target, path),
    }
    give_mode(path, entry.mode)
}

fn give_mode(path: &Path, mode: u32) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt as _;
    fs::set_permissions(path, fs::Permissions::from_mode(mode))
}

fn is_program(path: &Path) -> Result<bool> {
    use std::os::unix::fs::PermissionsExt as _;
    let metadata = fs::metadata(path).map_err(Failure::at(path))?;
    Ok(metadata.permissions().mode() & 0o111 != 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt as _;

    fn mode(path: &Path) -> u32 {
        fs::metadata(path).unwrap().permissions().mode() & 0o7777
    }

    #[test]
    fn what_was_planned_is_what_gets_written() {
        let place = tempfile::tempdir().unwrap();
        let program = place.path().join("made elsewhere");
        fs::write(&program, "program").unwrap();
        let mut tree = Tree::default();
        tree.file("lib/thing/run", &program, 0o4755);
        tree.link("bin/run", "../lib/thing/run");
        tree.bytes("share/note", "words");

        let written = place.path().join("written");
        tree.write_to(&written).unwrap();

        assert_eq!(fs::read(written.join("bin/run")).unwrap(), b"program");
        assert_eq!(mode(&written.join("lib/thing/run")), 0o4755);
        assert_eq!(fs::read(written.join("share/note")).unwrap(), b"words");
        assert_eq!(mode(&written.join("share/note")), PLAIN);
    }

    #[test]
    fn leftovers_of_a_former_package_are_removed() {
        let place = tempfile::tempdir().unwrap();
        fs::write(place.path().join("old"), "").unwrap();
        let mut tree = Tree::default();
        tree.bytes("new", "");
        tree.write_to(place.path()).unwrap();
        assert!(!place.path().join("old").exists());
        assert!(place.path().join("new").exists());
    }

    #[test]
    fn a_directory_keeps_its_links_and_its_programs() {
        let place = tempfile::tempdir().unwrap();
        fs::create_dir(place.path().join("inner")).unwrap();
        let program = place.path().join("inner/program");
        fs::write(&program, "").unwrap();
        give_mode(&program, 0o700).unwrap();
        std::os::unix::fs::symlink("inner/program", place.path().join("link")).unwrap();

        let mut tree = Tree::default();
        tree.directory(Path::new("kept"), place.path()).unwrap();

        let found: Vec<_> = tree.entries().collect();
        assert_eq!(found[0].0, Path::new("kept/inner/program"));
        assert_eq!(found[0].1.mode, PROGRAM);
        assert_eq!(found[1].1.content, Content::Link("inner/program".into()));
    }

    #[test]
    fn directories_come_before_what_they_hold() {
        let mut tree = Tree::default();
        tree.bytes("a/b/c", "");
        tree.bytes("a/d", "");
        let deeper = tree.below("usr");
        assert_eq!(
            deeper.directories(),
            ["usr", "usr/a", "usr/a/b"].map(Path::new)
        );
    }

    #[test]
    fn a_missing_file_is_named() {
        let place = tempfile::tempdir().unwrap();
        let mut tree = Tree::default();
        tree.file("program", Path::new("/nowhere/program"), PROGRAM);
        let error = tree.write_to(place.path()).unwrap_err();
        assert!(error.to_string().contains("program"), "{error}");
    }
}
