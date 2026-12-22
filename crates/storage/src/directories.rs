//! Where the operating system wants applications to keep their files.

use crate::private_files::create_directory;
use solstice_application::ports::storage::StorageError;
use solstice_domain::ids::ProfileId;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

const NAME: &str = "solstice";
/// The name users see in Finder.
const MACOS_NAME: &str = "Solstice";

/// The directories of one installation. Nothing is created before [`Self::create`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Directories {
    data: PathBuf,
    cache: PathBuf,
    runtime: PathBuf,
}

impl Directories {
    /// The standard directories of the current user; `None` without a home directory.
    pub fn for_user() -> Option<Self> {
        let variable = |name: &str| std::env::var_os(name);
        if cfg!(target_os = "macos") {
            Self::macos(variable)
        } else {
            Self::xdg(variable)
        }
    }

    /// Everything under one directory: tests, portable installations.
    pub fn rooted_at(root: &Path) -> Self {
        Self {
            data: root.join("data"),
            cache: root.join("cache"),
            runtime: root.join("run"),
        }
    }

    fn xdg(variable: impl Fn(&str) -> Option<OsString>) -> Option<Self> {
        let home = absolute(variable("HOME"));
        let standard = |name: &str, fallback: &str| {
            absolute(variable(name)).or_else(|| home.as_ref().map(|home| home.join(fallback)))
        };
        let cache = standard("XDG_CACHE_HOME", ".cache")?.join(NAME);
        Some(Self {
            data: standard("XDG_DATA_HOME", ".local/share")?.join(NAME),
            runtime: absolute(variable("XDG_RUNTIME_DIR"))
                .map_or_else(|| cache.join("run"), |runtime| runtime.join(NAME)),
            cache,
        })
    }

    fn macos(variable: impl Fn(&str) -> Option<OsString>) -> Option<Self> {
        let library = absolute(variable("HOME"))?.join("Library");
        let cache = library.join("Caches").join(MACOS_NAME);
        Some(Self {
            data: library.join("Application Support").join(MACOS_NAME),
            runtime: cache.join("run"),
            cache,
        })
    }

    pub fn create(&self) -> Result<(), StorageError> {
        [
            &self.data,
            &self.cache,
            &self.runtime,
            &self.documents(),
            &self.assets(),
            &self.browser_profiles(),
            &self.downloaded_files(),
        ]
        .into_iter()
        .try_for_each(|directory| create_directory(directory))
    }

    /// Held by the running instance; see [`crate::InstanceLock`].
    pub fn data(&self) -> &Path {
        &self.data
    }

    pub fn cache(&self) -> &Path {
        &self.cache
    }

    /// For sockets: private, and possibly emptied when the user logs out.
    pub fn runtime(&self) -> &Path {
        &self.runtime
    }

    pub fn documents(&self) -> PathBuf {
        self.data.join("documents")
    }

    pub fn assets(&self) -> PathBuf {
        self.data.join("assets")
    }

    pub fn history(&self) -> PathBuf {
        self.data.join("history.db")
    }

    pub fn passwords(&self) -> PathBuf {
        self.data.join("passwords.db")
    }

    /// Where the database of another browser is copied while it is read.
    pub fn import_workshop(&self) -> PathBuf {
        self.data.join("importing")
    }

    /// Files that can be downloaded again, such as filter lists.
    pub fn downloaded_files(&self) -> PathBuf {
        self.cache.join("files")
    }

    /// Chromium wants the storage of every profile below one directory.
    pub fn browser_profiles(&self) -> PathBuf {
        self.data.join("profiles")
    }

    /// Cookies, site data and web cache of a profile. Created by Chromium.
    pub fn browser_profile(&self, profile: ProfileId) -> PathBuf {
        self.browser_profiles()
            .join(format!("profile-{}", profile.0))
    }
}

/// The XDG specification asks to ignore relative paths.
fn absolute(value: Option<OsString>) -> Option<PathBuf> {
    value.map(PathBuf::from).filter(|path| path.is_absolute())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    fn environment<'a>(
        variables: &'a [(&'a str, &'a str)],
    ) -> impl Fn(&str) -> Option<OsString> + 'a {
        move |name| {
            variables
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value.into())
        }
    }

    #[test]
    fn linux_follows_the_directories_chosen_by_the_user() {
        let directories = Directories::xdg(environment(&[
            ("HOME", "/home/ada"),
            ("XDG_DATA_HOME", "/data"),
            ("XDG_CACHE_HOME", "/cache"),
            ("XDG_RUNTIME_DIR", "/run/user/1000"),
        ]))
        .unwrap();
        assert_eq!(directories.data(), Path::new("/data/solstice"));
        assert_eq!(directories.cache(), Path::new("/cache/solstice"));
        assert_eq!(directories.runtime(), Path::new("/run/user/1000/solstice"));
    }

    #[test]
    fn linux_falls_back_to_the_home_directory() {
        let directories = Directories::xdg(environment(&[
            ("HOME", "/home/ada"),
            ("XDG_DATA_HOME", "rel"),
        ]))
        .unwrap();
        assert_eq!(
            directories.data(),
            Path::new("/home/ada/.local/share/solstice")
        );
        assert_eq!(directories.cache(), Path::new("/home/ada/.cache/solstice"));
        assert!(directories.runtime().starts_with(directories.cache()));
    }

    #[test]
    fn macos_uses_the_library_directory() {
        let directories = Directories::macos(environment(&[("HOME", "/Users/ada")])).unwrap();
        assert_eq!(
            directories.data(),
            Path::new("/Users/ada/Library/Application Support/Solstice")
        );
        assert_eq!(
            directories.cache(),
            Path::new("/Users/ada/Library/Caches/Solstice")
        );
    }

    #[test]
    fn there_is_nowhere_to_write_without_a_home() {
        assert_eq!(Directories::xdg(environment(&[])), None);
        assert_eq!(Directories::macos(environment(&[])), None);
    }

    #[test]
    fn created_directories_are_private() {
        let root = tempfile::tempdir().unwrap();
        let directories = Directories::rooted_at(root.path());
        directories.create().unwrap();
        for path in [
            directories.data().to_owned(),
            directories.runtime().to_owned(),
            directories.documents(),
            directories.browser_profiles(),
        ] {
            let mode = fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o700, "{}", path.display());
        }
    }

    #[test]
    fn profiles_do_not_share_a_directory() {
        let directories = Directories::rooted_at(Path::new("/x"));
        let first = directories.browser_profile(ProfileId(1));
        assert_ne!(first, directories.browser_profile(ProfileId(2)));
        assert!(first.starts_with(directories.browser_profiles()));
    }
}
