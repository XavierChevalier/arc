//! The folders where people keep their files.

use std::env;
#[cfg(any(target_os = "linux", test))]
use std::ffi::OsString;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UserFolders {
    pub home: PathBuf,
    pub downloads: PathBuf,
    pub pictures: PathBuf,
}

impl UserFolders {
    /// `None` without a home directory.
    pub fn find() -> Option<Self> {
        let home = env::home_dir().filter(|home| home.is_absolute())?;
        Some(Self::below(&home))
    }

    #[cfg(target_os = "macos")]
    fn below(home: &Path) -> Self {
        Self::usual(home)
    }

    #[cfg(target_os = "linux")]
    fn below(home: &Path) -> Self {
        Self::declared(home, |name| env::var_os(name))
    }

    fn usual(home: &Path) -> Self {
        Self {
            home: home.into(),
            downloads: home.join("Downloads"),
            pictures: home.join("Pictures"),
        }
    }

    /// Desktops translate these names, and write their choice in a file made to be read by
    /// shells.
    #[cfg(any(target_os = "linux", test))]
    fn declared(home: &Path, variable: impl Fn(&str) -> Option<OsString>) -> Self {
        let configuration = variable("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .unwrap_or_else(|| home.join(".config"));
        let list = std::fs::read_to_string(configuration.join("user-dirs.dirs"));
        let list = list.unwrap_or_default();
        let usual = Self::usual(home);
        Self {
            downloads: folder(&list, "XDG_DOWNLOAD_DIR", home).unwrap_or(usual.downloads),
            pictures: folder(&list, "XDG_PICTURES_DIR", home).unwrap_or(usual.pictures),
            home: usual.home,
        }
    }
}

/// The value of a line such as `XDG_PICTURES_DIR="$HOME/Images"`. Pointing to the home directory
/// itself is how a folder is turned off.
#[cfg(any(target_os = "linux", test))]
fn folder(list: &str, name: &str, home: &Path) -> Option<PathBuf> {
    let value = list.lines().rev().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        (key.trim() == name).then_some(value)
    })?;
    let value = value.trim().strip_prefix('"')?.strip_suffix('"')?;
    let value = value.replace('\\', "");
    let path = match value.strip_prefix("$HOME") {
        Some(rest) => home.join(rest.trim_start_matches('/')),
        None => PathBuf::from(value),
    };
    (path.is_absolute() && path != home).then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn declaring(list: &str) -> (tempfile::TempDir, UserFolders) {
        let home = tempfile::tempdir().unwrap();
        fs::create_dir(home.path().join(".config")).unwrap();
        fs::write(home.path().join(".config/user-dirs.dirs"), list).unwrap();
        let folders = UserFolders::declared(home.path(), |_| None);
        (home, folders)
    }

    #[test]
    fn a_desktop_may_name_the_folders_in_the_language_of_the_user() {
        let list = "# Written by a tool\nXDG_DOWNLOAD_DIR=\"$HOME/Téléchargements\"\n\
                    XDG_PICTURES_DIR=\"/media/disk/My\\ Pictures\"\n";
        let (home, folders) = declaring(list);
        assert_eq!(folders.downloads, home.path().join("Téléchargements"));
        assert_eq!(folders.pictures, Path::new("/media/disk/My Pictures"));
    }

    #[test]
    fn folders_that_are_turned_off_or_unreadable_get_their_usual_names() {
        let list = "XDG_DOWNLOAD_DIR=\"$HOME/\"\nXDG_PICTURES_DIR=relative\n";
        let (home, folders) = declaring(list);
        assert_eq!(folders.downloads, home.path().join("Downloads"));
        assert_eq!(folders.pictures, home.path().join("Pictures"));
    }

    #[test]
    fn a_home_without_configuration_has_the_usual_folders() {
        let home = Path::new("/nowhere/ada");
        let folders = UserFolders::declared(home, |_| None);
        assert_eq!(folders, UserFolders::usual(home));
    }
}
