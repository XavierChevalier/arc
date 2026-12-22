//! Packages for Debian, Ubuntu and their relatives: an `ar` archive of a version, of a
//! description and of the files.

use super::installation::sandbox;
use crate::archive::write_tar_gz;
use crate::failure::{Failure, Result};
use crate::product::{PROGRAM, SUMMARY, VERSION, fill};
use crate::tree::{Content, PROGRAM as PROGRAM_MODE, Tree};
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::Path;

const CONTROL: &str = include_str!("../../../packaging/linux/control");
const AFTER_INSTALLATION: &str = include_str!("../../../packaging/linux/postinst");
const BEFORE_REMOVAL: &str = include_str!("../../../packaging/linux/prerm");
/// The program that isolates sites belongs to root and runs with its rights: where the system
/// keeps ordinary programs from making namespaces, as Ubuntu does, it is the only one who can.
const SETUID: u32 = 0o4755;

#[derive(Clone, Copy, Debug)]
pub(super) struct Description<'a> {
    /// In the words of Debian: `amd64`.
    pub(super) architecture: &'a str,
    /// `Name <address>`.
    pub(super) maintainer: &'a str,
    /// Oldest version of the C library that runs the program: `2.35`.
    pub(super) glibc: &'a str,
}

pub(super) fn file_name(architecture: &str) -> String {
    format!("{PROGRAM}_{VERSION}_{architecture}.deb")
}

/// Debian has names of its own for processors.
pub(super) fn architecture(rust: &str) -> &str {
    match rust {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        other => other,
    }
}

/// Writes a package that installs `tree` in `/usr`.
pub(super) fn save(tree: &Tree, about: Description<'_>, date: u64, path: &Path) -> Result<()> {
    let mut files = tree.clone();
    files.set_mode(&sandbox(), SETUID)?;
    let mut control = Tree::default();
    let size = size_in_kilobytes(&files)?.to_string();
    let values = [
        ("program", PROGRAM),
        ("version", VERSION),
        ("summary", SUMMARY),
        ("architecture", about.architecture),
        ("maintainer", about.maintainer),
        ("glibc", about.glibc),
        ("size", &size),
    ];
    control.bytes("control", fill(CONTROL, &values)?);
    for (name, script) in [("postinst", AFTER_INSTALLATION), ("prerm", BEFORE_REMOVAL)] {
        control.bytes(name, script);
        control.set_mode(name, PROGRAM_MODE)?;
    }
    let save = || {
        let control = write_tar_gz(&control, date, Vec::new())?;
        let data = write_tar_gz(&files.below("usr"), date, Vec::new())?;
        let members = [
            ("debian-binary", b"2.0\n".as_slice()),
            ("control.tar.gz", &control),
            ("data.tar.gz", &data),
        ];
        let mut file = BufWriter::new(File::create(path)?);
        write_ar(&members, date, &mut file)?;
        file.flush()
    };
    save().map_err(Failure::at(path))
}

fn size_in_kilobytes(tree: &Tree) -> Result<u64> {
    let mut size = 0;
    for (_, entry) in tree.entries() {
        size += match &entry.content {
            Content::File(source) => source.metadata().map_err(Failure::at(source))?.len(),
            Content::Bytes(bytes) => bytes.len() as u64,
            Content::Link(_) => 0,
        };
    }
    Ok(size.div_ceil(1024))
}

/// The oldest of archives: a line of fixed width before each member, and members of even length.
fn write_ar(members: &[(&str, &[u8])], date: u64, file: &mut impl Write) -> io::Result<()> {
    file.write_all(b"!<arch>\n")?;
    for (name, content) in members {
        let size = content.len();
        writeln!(
            file,
            "{name:<16}{date:<12}{0:<6}{0:<6}100644  {size:<10}`",
            0
        )?;
        file.write_all(content)?;
        if size % 2 == 1 {
            file.write_all(b"\n")?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::read::GzDecoder;
    use std::collections::BTreeMap;
    use std::io::Read as _;

    /// Members of an `ar` archive.
    fn members(archive: &[u8]) -> Vec<(String, Vec<u8>)> {
        let mut rest = archive.strip_prefix(b"!<arch>\n").unwrap();
        let mut members = Vec::new();
        while !rest.is_empty() {
            let (line, after) = rest.split_at(60);
            assert!(line.ends_with(b"`\n"));
            let field = |range: std::ops::Range<usize>| {
                String::from_utf8(line[range].to_vec())
                    .unwrap()
                    .trim()
                    .to_owned()
            };
            let size: usize = field(48..58).parse().unwrap();
            members.push((field(0..16), after[..size].to_vec()));
            rest = &after[size + size % 2..];
        }
        members
    }

    /// Mode and content of the files of a compressed archive.
    fn files(archive: &[u8]) -> BTreeMap<String, (u32, String)> {
        let mut archive = tar::Archive::new(GzDecoder::new(archive));
        let entries = archive.entries().unwrap();
        entries
            .map(|entry| {
                let mut entry = entry.unwrap();
                assert_eq!(
                    entry.header().uid().unwrap(),
                    0,
                    "everything belongs to root"
                );
                let mut content = String::new();
                entry.read_to_string(&mut content).unwrap();
                let path = entry.path().unwrap().display().to_string();
                (path, (entry.header().mode().unwrap(), content))
            })
            .collect()
    }

    fn package() -> Vec<(String, Vec<u8>)> {
        let mut tree = Tree::default();
        tree.bytes(sandbox(), "s".repeat(1025));
        let about = Description {
            architecture: "amd64",
            maintainer: "Ada <ada@example.test>",
            glibc: "2.35",
        };
        let place = tempfile::tempdir().unwrap();
        let path = place.path().join("package.deb");
        save(&tree, about, 7, &path).unwrap();
        members(&std::fs::read(path).unwrap())
    }

    #[test]
    fn a_package_has_the_three_members_in_the_order_that_dpkg_wants() {
        let names: Vec<_> = package().into_iter().map(|(name, _)| name).collect();
        assert_eq!(names, ["debian-binary", "control.tar.gz", "data.tar.gz"]);
        assert_eq!(package()[0].1, b"2.0\n");
    }

    #[test]
    fn the_sandbox_is_installed_with_the_rights_of_root() {
        let files = files(&package()[2].1);
        assert_eq!(files["usr/lib/solstice/chrome-sandbox"].0, 0o4755);
    }

    #[test]
    fn the_description_is_complete() {
        let control = files(&package()[1].1);
        let description = &control["control"].1;
        for line in [
            "Package: solstice",
            "Architecture: amd64",
            "Maintainer: Ada <ada@example.test>",
            "Installed-Size: 2",
        ] {
            assert!(description.lines().any(|found| found == line), "{line}");
        }
        assert!(description.contains("libc6 (>= 2.35)"));
        let more = |line: &str| line.starts_with(' ') || line.contains(": ");
        assert!(description.lines().all(more), "a stray line breaks dpkg");
    }

    #[test]
    fn what_the_installation_declares_the_removal_takes_back() {
        let control = files(&package()[1].1);
        let names = |script: &str, verb: &str| -> Vec<String> {
            let lines = control[script].1.lines().filter(|line| line.contains(verb));
            lines
                .map(|line| line.split_whitespace().rev().nth(1).unwrap().to_owned())
                .collect()
        };
        assert_eq!(control["postinst"].0, 0o755);
        assert!(!names("prerm", "--remove").is_empty());
        for name in names("prerm", "--remove") {
            assert!(
                control["postinst"]
                    .1
                    .contains(&format!("{name} /usr/bin/solstice 50"))
            );
        }
    }

    #[test]
    fn processors_have_the_names_of_debian() {
        assert_eq!(architecture("x86_64"), "amd64");
        assert_eq!(architecture("aarch64"), "arm64");
        assert_eq!(architecture("riscv64"), "riscv64");
    }
}
