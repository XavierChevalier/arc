//! The directory that becomes an `AppImage`: the installation, and at its top what the tools and
//! the desktops look for before they start it.

use super::installation::{DESKTOP_ENTRY, icon_path};
use crate::product::PROGRAM;
use crate::tree::Tree;

/// Largest picture that every version of the tools accepts.
const ICON_SIDE: u32 = 256;

pub(super) fn image(installation: &Tree) -> Tree {
    let mut tree = installation.below("usr");
    tree.link("AppRun", format!("usr/bin/{PROGRAM}"));
    tree.bytes(format!("{PROGRAM}.desktop"), DESKTOP_ENTRY);
    let icon = format!("usr/{}", icon_path(ICON_SIDE));
    tree.link(format!("{PROGRAM}.png"), &icon);
    tree.link(".DirIcon", icon);
    tree
}
