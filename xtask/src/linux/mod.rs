//! Packages for Linux: one installation, wrapped as a directory, an archive, a Debian package and
//! the directory of an `AppImage`.

mod checks;
mod debian;
mod image;
mod installation;

use crate::archive::save_tar_gz;
use crate::cargo::{self, Build};
use crate::chromium::{Chromium, is_library};
use crate::failure::{Failure, Result, run};
use crate::icons::Icon;
use crate::licences;
use crate::product::{NAME, PROGRAM, VERSION};
use crate::request::Request;
use crate::tree::Tree;
use installation::Parts;
use std::env::consts::ARCH;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The program finds the libraries of Chromium next to itself, wherever it is.
const LINKER: [&str; 1] = ["-Wl,-rpath,$ORIGIN"];

pub(crate) fn bundle(request: &Request) -> Result<Vec<PathBuf>> {
    let products = cargo::build(&Build {
        programs: &[PROGRAM],
        release: request.release,
        linker: &LINKER,
        environment: &[],
    })?;
    let program = products.program(PROGRAM)?;
    let chromium = Chromium::at(products.chromium()?);
    let work = request.output.join("work");
    lighten(&chromium, &work)?;
    let tree = installation::installation(Parts {
        program,
        chromium: &chromium,
        libraries: &work,
        icon: &Icon::of_the_brand()?,
        licences: &licences::document(&format!("{ARCH}-unknown-linux-gnu"))?,
        date: &request.day(),
    })?;

    let name = format!("{PROGRAM}-{VERSION}-linux-{ARCH}");
    let directory = request.output.join(&name);
    tree.write_to(&directory)?;
    checks::starts(&directory.join("bin").join(PROGRAM))?;

    let archive = request.output.join(format!("{name}.tar.gz"));
    save_tar_gz(&tree.below(&name), request.date, &archive)?;
    let image = request.output.join(format!("{NAME}.AppDir"));
    image::image(&tree).write_to(&image)?;
    let package = debian_package(&tree, program, request)?;

    fs::remove_dir_all(&work).map_err(Failure::at(&work))?;
    if !chromium.is_official() {
        eprintln!(
            "warning: this Chromium does not come from an archive whose checksum was verified. \
             Do not give these packages to anybody."
        );
    }
    Ok(vec![directory, archive, package, image])
}

/// The libraries come with the names of all their functions, a third of their weight.
fn lighten(chromium: &Chromium, work: &Path) -> Result<()> {
    fs::create_dir_all(work).map_err(Failure::at(work))?;
    for name in chromium.linux_files()? {
        if is_library(&name) {
            let mut strip = Command::new("strip");
            strip.arg("-o").arg(work.join(&name));
            run(strip.arg(chromium.path(&name)))?;
        }
    }
    Ok(())
}

fn debian_package(tree: &Tree, program: &Path, request: &Request) -> Result<PathBuf> {
    let architecture = debian::architecture(ARCH);
    let content = fs::read(program).map_err(Failure::at(program))?;
    let (major, minor) = checks::oldest_glibc(&content)
        .ok_or_else(|| Failure::Refused("the program does not use the C library".into()))?;
    let path = request.output.join(debian::file_name(architecture));
    let about = debian::Description {
        architecture,
        maintainer: &request.maintainer,
        glibc: &format!("{major}.{minor}"),
    };
    debian::save(tree, about, request.date, &path)?;
    Ok(path)
}

#[cfg(test)]
mod tests;
