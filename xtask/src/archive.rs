//! Compressed archives, the same to the last byte for the same content.

use crate::failure::{Failure, Result};
use crate::tree::{Content, Entry, Tree};
use flate2::Compression;
use flate2::write::GzEncoder;
use std::fs::File;
use std::io::{self, BufWriter, Read, Write};
use std::path::Path;
use tar::{Builder, EntryType, Header};

/// Writes the tree as a `.tar.gz` owned by root. Everything bears the same `date`, in seconds
/// since 1970.
pub(crate) fn write_tar_gz<W: Write>(tree: &Tree, date: u64, destination: W) -> io::Result<W> {
    let packer = GzEncoder::new(destination, Compression::best());
    let mut archive = Builder::new(packer);
    for directory in tree.directories() {
        let mut header = header(EntryType::Directory, 0o755, 0, date);
        archive.append_data(&mut header, directory, io::empty())?;
    }
    for (path, entry) in tree.entries() {
        append(&mut archive, path, entry, date)?;
    }
    archive.into_inner()?.finish()
}

/// The same, to a file.
pub(crate) fn save_tar_gz(tree: &Tree, date: u64, path: &Path) -> Result<()> {
    let save = || {
        let file = BufWriter::new(File::create(path)?);
        write_tar_gz(tree, date, file)?.flush()
    };
    save().map_err(Failure::at(path))
}

fn append(
    archive: &mut Builder<impl Write>,
    path: &Path,
    entry: &Entry,
    date: u64,
) -> io::Result<()> {
    let mut file = |size: u64, content: &mut dyn Read| {
        let mut header = header(EntryType::Regular, entry.mode, size, date);
        archive.append_data(&mut header, path, content)
    };
    match &entry.content {
        Content::File(source) => {
            let mut source = File::open(source).map_err(|error| {
                io::Error::new(error.kind(), format!("{}: {error}", source.display()))
            })?;
            file(source.metadata()?.len(), &mut source)
        }
        Content::Bytes(bytes) => file(bytes.len() as u64, &mut bytes.as_slice()),
        Content::Link(target) => {
            let mut header = header(EntryType::Symlink, entry.mode, 0, date);
            archive.append_link(&mut header, path, target)
        }
    }
}

fn header(kind: EntryType, mode: u32, size: u64, date: u64) -> Header {
    let mut header = Header::new_gnu();
    header.set_entry_type(kind);
    header.set_mode(mode);
    header.set_size(size);
    header.set_mtime(date);
    header.set_uid(0);
    header.set_gid(0);
    header
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::read::GzDecoder;
    use std::path::PathBuf;

    fn tree() -> Tree {
        let mut tree = Tree::default();
        tree.bytes("lib/words", "some words");
        tree.link("bin/words", "../lib/words");
        tree
    }

    fn listing(archive: &[u8]) -> Vec<(PathBuf, EntryType, u32, u64)> {
        let mut archive = tar::Archive::new(GzDecoder::new(archive));
        let entries = archive.entries().unwrap();
        entries
            .map(|entry| {
                let entry = entry.unwrap();
                let header = entry.header();
                (
                    entry.path().unwrap().into_owned(),
                    header.entry_type(),
                    header.mode().unwrap(),
                    header.mtime().unwrap(),
                )
            })
            .collect()
    }

    #[test]
    fn an_archive_holds_the_directories_the_files_and_the_links() {
        let archive = write_tar_gz(&tree(), 42, Vec::new()).unwrap();
        assert_eq!(
            listing(&archive),
            [
                ("bin".into(), EntryType::Directory, 0o755, 42),
                ("lib".into(), EntryType::Directory, 0o755, 42),
                ("bin/words".into(), EntryType::Symlink, 0o777, 42),
                ("lib/words".into(), EntryType::Regular, 0o644, 42),
            ]
        );
    }

    #[test]
    fn the_same_files_give_the_same_archive() {
        let archive = |date| write_tar_gz(&tree(), date, Vec::new()).unwrap();
        assert_eq!(archive(42), archive(42));
        assert_ne!(archive(42), archive(43));
    }

    #[test]
    fn unpacking_gives_the_words_back() {
        let place = tempfile::tempdir().unwrap();
        let archive = write_tar_gz(&tree(), 0, Vec::new()).unwrap();
        tar::Archive::new(GzDecoder::new(archive.as_slice()))
            .unpack(place.path())
            .unwrap();
        let read = std::fs::read(place.path().join("bin/words")).unwrap();
        assert_eq!(read, b"some words");
    }
}
