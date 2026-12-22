//! Packages for macOS: an application and the disk image it is given in.

mod application;
mod signing;

use crate::cargo::{self, Build};
use crate::chromium::Chromium;
use crate::failure::{Failure, Result, insist, output, run};
use crate::icons::Icon;
use crate::licences;
use crate::product::{NAME, VERSION};
use crate::request::{Request, Signature};
use crate::tree::Tree;
use application::{MINIMUM_SYSTEM, Parts};
use std::env::consts::ARCH;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::Duration;

/// How long to leave the system alone each time it holds the volume of the disk image.
const PAUSES: [Duration; 4] = [
    Duration::from_secs(5),
    Duration::from_secs(10),
    Duration::from_secs(20),
    Duration::from_secs(40),
];

/// Names of the programs for cargo.
const PROGRAM: &str = "solstice";
const HELPER: &str = "solstice-helper";

pub(crate) fn bundle(request: &Request) -> Result<Vec<PathBuf>> {
    let products = cargo::build(&Build {
        programs: &[PROGRAM, HELPER],
        release: request.release,
        linker: &[],
        environment: &[("MACOSX_DEPLOYMENT_TARGET", MINIMUM_SYSTEM)],
    })?;
    let chromium = Chromium::at(products.chromium()?);
    let tree = application::application(Parts {
        program: products.program(PROGRAM)?,
        helper: products.program(HELPER)?,
        chromium: &chromium,
        icon: &Icon::of_the_brand()?.icns()?,
        licences: &licences::document(&format!("{ARCH}-apple-darwin"))?,
    })?;

    // What the disk image shows: the application, and where to drop it.
    let shown = request.output.join("macos");
    let name = format!("{NAME}.app");
    let mut disk = tree.below(&name);
    disk.link("Applications", "/Applications");
    disk.write_to(&shown)?;
    let application = shown.join(&name);
    sign(&tree, &application, request)?;
    starts(&application)?;

    let image = request
        .output
        .join(format!("{NAME}-{VERSION}-macos-{ARCH}.dmg"));
    make_image(&shown, &image, &request.signature)?;
    if !chromium.is_official() {
        eprintln!(
            "warning: this Chromium does not come from an archive whose checksum was verified"
        );
    }
    Ok(vec![application, image])
}

fn sign(tree: &Tree, application: &Path, request: &Request) -> Result<()> {
    let identity = request.signature.identity.as_deref();
    for step in signing::steps(tree) {
        let rights = match step.rights.file() {
            Some((name, content)) => {
                let path = request.output.join(name);
                fs::write(&path, content).map_err(Failure::at(&path))?;
                Some(path)
            }
            None => None,
        };
        let mut codesign = Command::new("codesign");
        codesign.args(signing::arguments(identity, rights.as_deref()));
        run(codesign.arg(application.join(&step.path)))?;
        if let Some(rights) = rights {
            fs::remove_file(&rights).map_err(Failure::at(&rights))?;
        }
    }
    let mut verification = Command::new("codesign");
    run(verification.args(["--verify", "--deep"]).arg(application))
}

/// Starts the program of the application, which loads the framework and says its version.
fn starts(application: &Path) -> Result<()> {
    let mut program = Command::new(application.join("Contents/MacOS").join(NAME));
    output(program.env_clear().arg("--version")).map(drop)
}

fn make_image(shown: &Path, image: &Path, signature: &Signature) -> Result<()> {
    let mut hdiutil = Command::new("hdiutil");
    hdiutil.args([
        "create",
        "-ov",
        "-format",
        "ULMO",
        "-volname",
        NAME,
        "-srcfolder",
    ]);
    hdiutil.arg(shown).arg(image);
    // It mounts a volume, which macOS inspects: "Resource busy" when that is not over in time.
    insist(&PAUSES, thread::sleep, || run(&mut hdiutil))?;
    if let Some(identity) = &signature.identity {
        let mut codesign = Command::new("codesign");
        run(codesign
            .args(["--force", "--timestamp", "--sign", identity])
            .arg(image))?;
    }
    if let Some(profile) = &signature.notary {
        let mut submission = Command::new("xcrun");
        submission.args([
            "notarytool",
            "submit",
            "--wait",
            "--keychain-profile",
            profile,
        ]);
        run(submission.arg(image))?;
        run(Command::new("xcrun").args(["stapler", "staple"]).arg(image))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
