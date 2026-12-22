//! Where the files go on Linux. The same tree goes to `/usr`, to the home of a user or to an
//! image: nothing in it says where it is.

use crate::chromium::{Chromium, LOCALES, SANDBOX};
use crate::failure::Result;
use crate::icons::{Icon, SIDES};
use crate::product::{IDENTIFIER, NAME, PROGRAM, SUMMARY, VERSION, fill};
use crate::tree::{PLAIN, PROGRAM as PROGRAM_MODE, Tree};
use std::path::Path;

pub(super) const DESKTOP_ENTRY: &str = include_str!("../../../packaging/linux/solstice.desktop");
const METAINFO: &str = include_str!("../../../packaging/linux/metainfo.xml");
/// One colour, which desktops choose: for places where a picture would be too much.
const MARK: &str = include_str!("../../../assets/brand/mark.svg");
const COPYRIGHT: &str = include_str!("../../../packaging/linux/copyright");

/// What an installation is made of.
#[derive(Clone, Copy, Debug)]
pub(super) struct Parts<'a> {
    pub(super) program: &'a Path,
    pub(super) chromium: &'a Chromium,
    /// Where the libraries of Chromium are once made lighter.
    pub(super) libraries: &'a Path,
    pub(super) icon: &'a Icon,
    /// Licences of the libraries.
    pub(super) licences: &'a str,
    /// Of the version, as `2026-12-21`.
    pub(super) date: &'a str,
}

/// Directory of the program and of Chromium.
pub(super) fn home() -> String {
    format!("lib/{PROGRAM}")
}

pub(super) fn sandbox() -> String {
    format!("{}/{SANDBOX}", home())
}

pub(super) fn icon_path(side: u32) -> String {
    format!("share/icons/hicolor/{side}x{side}/apps/{PROGRAM}.png")
}

pub(super) fn installation(parts: Parts<'_>) -> Result<Tree> {
    let mut tree = Tree::default();
    program(&mut tree, parts)?;
    presentation(&mut tree, parts)?;
    let papers = format!("share/doc/{PROGRAM}");
    let chromium = parts.chromium;
    tree.bytes(
        format!("{papers}/copyright"),
        fill(COPYRIGHT, &[("version", VERSION)])?,
    );
    tree.bytes(format!("{papers}/THIRD-PARTY.txt"), parts.licences);
    tree.file(
        format!("{papers}/CHROMIUM-LICENSE.txt"),
        &chromium.licence(),
        PLAIN,
    );
    tree.file(
        format!("{papers}/CHROMIUM-CREDITS.html"),
        &chromium.credits(),
        PLAIN,
    );
    Ok(tree)
}

/// Chromium looks for its files next to its library, and for its sandbox next to the program:
/// everything shares one directory.
fn program(tree: &mut Tree, parts: Parts<'_>) -> Result<()> {
    let home = home();
    tree.link(format!("bin/{PROGRAM}"), format!("../{home}/{PROGRAM}"));
    tree.file(format!("{home}/{PROGRAM}"), parts.program, PROGRAM_MODE);
    for name in parts.chromium.linux_files()? {
        let lighter = parts.libraries.join(&name);
        let source = if lighter.exists() {
            lighter
        } else {
            parts.chromium.path(&name)
        };
        let mode = if name == SANDBOX { PROGRAM_MODE } else { PLAIN };
        tree.file(format!("{home}/{name}"), &source, mode);
    }
    tree.directory(
        Path::new(&format!("{home}/{LOCALES}")),
        &parts.chromium.path(LOCALES),
    )
}

/// What desktops and software centres show.
fn presentation(tree: &mut Tree, parts: Parts<'_>) -> Result<()> {
    tree.bytes(
        format!("share/applications/{PROGRAM}.desktop"),
        DESKTOP_ENTRY,
    );
    let values = [
        ("identifier", IDENTIFIER),
        ("name", NAME),
        ("program", PROGRAM),
        ("summary", SUMMARY),
        ("version", VERSION),
        ("date", parts.date),
    ];
    tree.bytes(
        format!("share/metainfo/{IDENTIFIER}.metainfo.xml"),
        fill(METAINFO, &values)?,
    );
    for side in SIDES {
        tree.bytes(icon_path(side), parts.icon.png(side)?);
    }
    tree.bytes(
        format!("share/icons/hicolor/scalable/apps/{PROGRAM}.svg"),
        Icon::svg(),
    );
    tree.bytes(
        format!("share/icons/hicolor/symbolic/apps/{PROGRAM}-symbolic.svg"),
        MARK,
    );
    Ok(())
}
