//! Files that can act on the computer once opened, and therefore deserve a question first.

use super::file_name::{extension, sanitize_file_name};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Platform {
    MacOs,
    Linux,
}

/// Why a file is dangerous, so that the question can say it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Danger {
    Program,
    Script,
    Installer,
    /// Contents look like a trusted folder once mounted.
    DiskImage,
    /// A small file that launches something else.
    Launcher,
    /// Settings applied to the whole system.
    Configuration,
    MacroDocument,
}

/// Dangerous everywhere. Windows programs are included: compatibility layers run them.
const ANYWHERE: &[(Danger, &[&str])] = &[
    (
        Danger::Program,
        &[
            "exe", "com", "scr", "pif", "cpl", "dll", "jar", "jnlp", "class", "wasm",
        ],
    ),
    (
        Danger::Script,
        &[
            "sh", "bash", "zsh", "fish", "csh", "ksh", "py", "pyc", "pyw", "rb", "pl", "php",
            "lua", "tcl", "ps1", "psm1", "bat", "cmd", "vbs", "vbe", "wsf", "wsh", "hta", "jse",
        ],
    ),
    (Danger::Installer, &["msi", "msp", "msix", "appx"]),
    (Danger::DiskImage, &["iso", "img", "vhd", "vhdx"]),
    (Danger::Launcher, &["lnk", "url", "scf"]),
    (Danger::Configuration, &["reg", "inf"]),
    (
        Danger::MacroDocument,
        &[
            "docm", "dotm", "xlsm", "xltm", "xlam", "xlsb", "xll", "pptm", "potm", "ppam", "ppsm",
            "sldm", "accdb", "accde", "mdb",
        ],
    ),
];

const MAC_OS: &[(Danger, &[&str])] = &[
    (
        Danger::Program,
        &[
            "app",
            "bundle",
            "kext",
            "plugin",
            "prefpane",
            "qlgenerator",
            "saver",
            "service",
            "dylib",
            "osax",
            "xpc",
        ],
    ),
    (
        Danger::Script,
        &[
            "command",
            "tool",
            "scpt",
            "scptd",
            "applescript",
            "jxa",
            "workflow",
            "action",
            "shortcut",
        ],
    ),
    (Danger::Installer, &["pkg", "mpkg", "xip"]),
    (
        Danger::DiskImage,
        &["dmg", "smi", "sparseimage", "sparsebundle", "cdr"],
    ),
    (
        Danger::Launcher,
        &[
            "terminal", "term", "webloc", "inetloc", "fileloc", "ftploc", "afploc",
        ],
    ),
    (
        Danger::Configuration,
        &["mobileconfig", "configprofile", "provisionprofile"],
    ),
];

const LINUX: &[(Danger, &[&str])] = &[
    (
        Danger::Program,
        &["appimage", "run", "bin", "elf", "so", "ko", "x86_64"],
    ),
    (
        Danger::Installer,
        &[
            "deb",
            "udeb",
            "rpm",
            "snap",
            "flatpak",
            "flatpakref",
            "flatpakrepo",
            "apk",
        ],
    ),
    (Danger::DiskImage, &["squashfs"]),
    (Danger::Launcher, &["desktop", "kdelnk"]),
    (Danger::Configuration, &["service", "timer", "repo"]),
];

/// Checked as well as the name: a program may be served without any extension.
const MIME_TYPES: &[(Danger, &[&str])] = &[
    (
        Danger::Program,
        &[
            "application/x-executable",
            "application/x-pie-executable",
            "application/x-sharedlib",
            "application/x-elf",
            "application/x-mach-binary",
            "application/x-msdownload",
            "application/x-msdos-program",
            "application/x-dosexec",
            "application/vnd.microsoft.portable-executable",
            "application/vnd.appimage",
            "application/java-archive",
            "application/x-java-archive",
            "application/x-java-jnlp-file",
        ],
    ),
    (
        Danger::Script,
        &[
            "application/x-sh",
            "application/x-shellscript",
            "text/x-shellscript",
            "application/x-csh",
            "application/x-applescript",
            "text/x-python",
            "application/x-bat",
        ],
    ),
    (
        Danger::Installer,
        &[
            "application/vnd.apple.installer+xml",
            "application/x-apple-installer-package",
            "application/vnd.debian.binary-package",
            "application/x-debian-package",
            "application/x-deb",
            "application/x-rpm",
            "application/x-redhat-package-manager",
            "application/vnd.flatpak",
            "application/vnd.flatpak.ref",
            "application/vnd.snap",
            "application/x-msi",
        ],
    ),
    (
        Danger::DiskImage,
        &[
            "application/x-apple-diskimage",
            "application/x-iso9660-image",
            "application/x-cd-image",
            "application/x-raw-disk-image",
        ],
    ),
    (
        Danger::Launcher,
        &["application/x-desktop", "application/x-ms-shortcut"],
    ),
    (Danger::Configuration, &["application/x-apple-aspen-config"]),
    (
        Danger::MacroDocument,
        &[
            "application/vnd.ms-word.document.macroenabled.12",
            "application/vnd.ms-word.template.macroenabled.12",
            "application/vnd.ms-excel.sheet.macroenabled.12",
            "application/vnd.ms-excel.template.macroenabled.12",
            "application/vnd.ms-excel.addin.macroenabled.12",
            "application/vnd.ms-powerpoint.presentation.macroenabled.12",
            "application/vnd.ms-powerpoint.slideshow.macroenabled.12",
        ],
    ),
];

/// What opening the file could do, `None` when it is only read.
pub fn danger_of(file_name: &str, mime_type: &str, platform: Platform) -> Option<Danger> {
    // The name is judged as it will be written on disk, tricks removed.
    let extension = extension(&sanitize_file_name(file_name));
    let specific = match platform {
        Platform::MacOs => MAC_OS,
        Platform::Linux => LINUX,
    };
    let mime_type = mime_type
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    extension
        .and_then(|extension| find(specific, &extension).or_else(|| find(ANYWHERE, &extension)))
        .or_else(|| find(MIME_TYPES, &mime_type))
}

fn find(table: &[(Danger, &[&str])], entry: &str) -> Option<Danger> {
    table
        .iter()
        .find(|(_, entries)| entries.contains(&entry))
        .map(|(danger, _)| *danger)
}

#[cfg(test)]
mod tests {
    use super::*;
    use Platform::{Linux, MacOs};
    use proptest::prelude::*;

    fn by_name(name: &str, platform: Platform) -> Option<Danger> {
        danger_of(name, "application/octet-stream", platform)
    }

    #[test]
    fn documents_and_media_are_harmless() {
        for name in [
            "report.pdf",
            "photo.JPG",
            "song.flac",
            "archive.tar.gz",
            "notes.docx",
            "README",
            "data.json",
        ] {
            for platform in [MacOs, Linux] {
                assert_eq!(by_name(name, platform), None, "{name}");
            }
        }
    }

    #[test]
    fn scripts_programs_and_macros_are_dangerous_everywhere() {
        for (name, danger) in [
            ("install.sh", Danger::Script),
            ("Setup.EXE", Danger::Program),
            ("game.jar", Danger::Program),
            ("budget.xlsm", Danger::MacroDocument),
            ("distribution.iso", Danger::DiskImage),
        ] {
            for platform in [MacOs, Linux] {
                assert_eq!(by_name(name, platform), Some(danger), "{name}");
            }
        }
    }

    #[test]
    fn each_system_has_its_own_dangers() {
        for (name, platform, other, danger) in [
            ("Thing.app", MacOs, Linux, Danger::Program),
            ("Thing.dmg", MacOs, Linux, Danger::DiskImage),
            ("Thing.pkg", MacOs, Linux, Danger::Installer),
            ("Thing.mobileconfig", MacOs, Linux, Danger::Configuration),
            ("thing.desktop", Linux, MacOs, Danger::Launcher),
            ("Thing.AppImage", Linux, MacOs, Danger::Program),
            ("thing.deb", Linux, MacOs, Danger::Installer),
        ] {
            assert_eq!(by_name(name, platform), Some(danger), "{name}");
            assert_eq!(by_name(name, other), None, "{name}");
        }
    }

    #[test]
    fn a_disguised_script_is_recognised() {
        for name in [
            "invoice.pdf.sh",
            "invoice.pdf      .sh",
            "invoice.sh ",
            "invoice.sh.",
            "invoice.s\u{200b}h",
            "invoice\u{202e}fdp.sh",
        ] {
            assert_eq!(by_name(name, Linux), Some(Danger::Script), "{name:?}");
        }
    }

    #[test]
    fn the_announced_type_counts_when_the_name_says_nothing() {
        let danger = danger_of(
            "installer",
            "Application/X-Executable; charset=binary",
            Linux,
        );
        assert_eq!(danger, Some(Danger::Program));
        assert_eq!(danger_of("notes", "text/plain", Linux), None);
    }

    proptest! {
        #[test]
        fn the_verdict_is_the_same_before_and_after_sanitising(name in any::<String>()) {
            for platform in [MacOs, Linux] {
                let sanitised = sanitize_file_name(&name);
                prop_assert_eq!(by_name(&name, platform), by_name(&sanitised, platform));
            }
        }
    }
}
