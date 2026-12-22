//! The content of `Solstice.app`. Chromium wants its library in a framework, and a small
//! application of its own for each kind of process, which macOS gives different rights.

use crate::chromium::{Chromium, FRAMEWORK_LICENCE};
use crate::failure::Result;
use crate::product::{IDENTIFIER, NAME, VERSION, fill};
use crate::tree::{PLAIN, PROGRAM, Tree};
use std::path::Path;

pub(super) const FRAMEWORK: &str = "Chromium Embedded Framework.framework";
/// Oldest system for which Chromium is built: `mac_min_system_version` in its
/// `build/config/mac/mac_sdk.gni`. The project of its bindings says less, but only speaks for them.
pub(super) const MINIMUM_SYSTEM: &str = "13.0";
/// The archive of Chromium holds the content of a framework. The system wants it in a version, and
/// links to it: `COPY_MAC_FRAMEWORK` in `cmake/cef_macros.cmake` of the archive does the same.
const FRAMEWORK_LINKS: [(&str, &str); 4] = [
    (
        "Chromium Embedded Framework",
        "Versions/Current/Chromium Embedded Framework",
    ),
    ("Libraries", "Versions/Current/Libraries"),
    ("Resources", "Versions/Current/Resources"),
    ("Versions/Current", "A"),
];

const INFO: &str = include_str!("../../../packaging/macos/Info.plist");
const HELPER_INFO: &str = include_str!("../../../packaging/macos/Helper-Info.plist");
const ENGLISH: &str = include_str!("../../../packaging/macos/en.lproj/InfoPlist.strings");
const FRENCH: &str = include_str!("../../../packaging/macos/fr.lproj/InfoPlist.strings");

/// A kind of process of Chromium.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Helper {
    /// As Chromium writes it between brackets, or nothing for the usual kind.
    kind: &'static str,
    /// Whether it compiles what it runs.
    pub(super) compiles: bool,
}

/// Chromium builds these names itself: none can be changed or left out.
pub(super) const HELPERS: [Helper; 5] = [
    Helper {
        kind: "",
        compiles: false,
    },
    Helper {
        kind: "Alerts",
        compiles: false,
    },
    Helper {
        kind: "GPU",
        compiles: true,
    },
    Helper {
        kind: "Plugin",
        compiles: false,
    },
    Helper {
        kind: "Renderer",
        compiles: true,
    },
];

impl Helper {
    pub(super) fn name(self) -> String {
        match self.kind {
            "" => format!("{NAME} Helper"),
            kind => format!("{NAME} Helper ({kind})"),
        }
    }

    fn identifier(self) -> String {
        match self.kind {
            "" => format!("{IDENTIFIER}.helper"),
            kind => format!("{IDENTIFIER}.helper.{}", kind.to_lowercase()),
        }
    }

    /// Inside the application.
    pub(super) fn path(self) -> String {
        format!("Contents/Frameworks/{}.app", self.name())
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Parts<'a> {
    pub(super) program: &'a Path,
    /// The program of the helpers, which only knows Chromium.
    pub(super) helper: &'a Path,
    pub(super) chromium: &'a Chromium,
    pub(super) icon: &'a [u8],
    /// Licences of the libraries.
    pub(super) licences: &'a str,
}

/// The inside of the application, from `Contents`.
pub(super) fn application(parts: Parts<'_>) -> Result<Tree> {
    let mut tree = Tree::default();
    tree.bytes("Contents/Info.plist", information()?);
    tree.bytes("Contents/PkgInfo", "APPL????");
    tree.file(format!("Contents/MacOS/{NAME}"), parts.program, PROGRAM);

    let resources = "Contents/Resources";
    tree.bytes(format!("{resources}/{NAME}.icns"), parts.icon);
    tree.bytes(format!("{resources}/en.lproj/InfoPlist.strings"), ENGLISH);
    tree.bytes(format!("{resources}/fr.lproj/InfoPlist.strings"), FRENCH);
    let papers = format!("{resources}/Licences");
    tree.bytes(format!("{papers}/THIRD-PARTY.txt"), parts.licences);
    let chromium = parts.chromium;
    tree.bytes(format!("{papers}/CHROMIUM-LICENSE.txt"), FRAMEWORK_LICENCE);
    tree.file(
        format!("{papers}/CHROMIUM-CREDITS.html"),
        &chromium.credits(),
        PLAIN,
    );

    let framework = format!("Contents/Frameworks/{FRAMEWORK}");
    tree.directory(
        Path::new(&format!("{framework}/Versions/A")),
        &chromium.path(FRAMEWORK),
    )?;
    for (link, target) in FRAMEWORK_LINKS {
        tree.link(format!("{framework}/{link}"), target);
    }
    for helper in HELPERS {
        let contents = format!("{}/Contents", helper.path());
        tree.bytes(
            format!("{contents}/Info.plist"),
            helper_information(helper)?,
        );
        tree.file(
            format!("{contents}/MacOS/{}", helper.name()),
            parts.helper,
            PROGRAM,
        );
    }
    Ok(tree)
}

fn information() -> Result<String> {
    let values = [
        ("identifier", IDENTIFIER),
        ("name", NAME),
        ("version", VERSION),
        ("minimum_system", MINIMUM_SYSTEM),
    ];
    fill(INFO, &values)
}

fn helper_information(helper: Helper) -> Result<String> {
    let (identifier, name) = (helper.identifier(), helper.name());
    let values = [
        ("identifier", identifier.as_str()),
        ("name", &name),
        ("version", VERSION),
        ("minimum_system", MINIMUM_SYSTEM),
    ];
    fill(HELPER_INFO, &values)
}
