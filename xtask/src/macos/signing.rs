//! Signatures. macOS refuses to run a program that bears none, and gives its rights to a name.

use super::application::{FRAMEWORK, HELPERS};
use crate::tree::{Content, Tree};
use std::ffi::OsString;
use std::path::Path;

/// Signs for this machine alone.
const NOBODY: &str = "-";

/// Rights that a program keeps under the hardened runtime.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Rights {
    None,
    /// To compile code and run it.
    Compile,
    /// To ask the user for the camera and other devices.
    Devices,
}

impl Rights {
    pub(super) fn file(self) -> Option<(&'static str, &'static str)> {
        match self {
            Self::None => None,
            Self::Compile => Some((
                "jit-entitlements.plist",
                include_str!("../../../packaging/macos/jit-entitlements.plist"),
            )),
            Self::Devices => Some((
                "entitlements.plist",
                include_str!("../../../packaging/macos/entitlements.plist"),
            )),
        }
    }
}

/// Something to sign, by its path inside the application.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Step {
    pub(super) path: String,
    pub(super) rights: Rights,
}

/// What to sign, in order: a signature covers those of everything inside.
pub(super) fn steps(application: &Tree) -> Vec<Step> {
    let framework = format!("Contents/Frameworks/{FRAMEWORK}");
    let step = |path: String, rights| Step { path, rights };
    let is_library = |path: &Path| {
        path.starts_with(&framework) && path.extension().is_some_and(|kind| kind == "dylib")
    };
    let libraries = application
        .entries()
        .filter(|(path, entry)| is_library(path) && !matches!(entry.content, Content::Link(_)))
        .map(|(path, _)| step(path.to_string_lossy().into_owned(), Rights::None));
    let mut steps: Vec<Step> = libraries.collect();
    steps.push(step(framework.clone(), Rights::None));
    steps.extend(HELPERS.map(|helper| {
        let rights = if helper.compiles {
            Rights::Compile
        } else {
            Rights::None
        };
        step(helper.path(), rights)
    }));
    steps.push(step(String::new(), Rights::Devices));
    steps
}

/// What to tell `codesign`. The hardened runtime, which Apple wants before it approves a program,
/// only loads libraries signed by the same identity: it is not possible without one.
pub(super) fn arguments(identity: Option<&str>, rights: Option<&Path>) -> Vec<OsString> {
    let mut arguments: Vec<OsString> = ["--force", "--sign", identity.unwrap_or(NOBODY)]
        .map(OsString::from)
        .into();
    if identity.is_some() {
        arguments.extend(["--timestamp", "--options", "runtime"].map(OsString::from));
    }
    if let Some(rights) = rights {
        arguments.extend(["--entitlements".into(), rights.into()]);
    }
    arguments
}
