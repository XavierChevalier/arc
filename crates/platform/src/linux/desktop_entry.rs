//! The file that tells the desktop which application we are and what we open.

use std::env;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub(super) const FILE_NAME: &str = "solstice.desktop";

/// Where applications are declared: the directory of the user first, then those of the system.
#[derive(Clone, Debug)]
pub(super) struct ApplicationDirectories {
    user: PathBuf,
    system: Vec<PathBuf>,
}

impl ApplicationDirectories {
    pub(super) fn from_environment(variable: impl Fn(&str) -> Option<OsString>) -> Option<Self> {
        let user = variable("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .or_else(|| Some(PathBuf::from(variable("HOME")?).join(".local/share")))?;
        let system = variable("XDG_DATA_DIRS")
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
        Some(Self {
            user: user.join("applications"),
            system: env::split_paths(&system)
                .map(|path| path.join("applications"))
                .collect(),
        })
    }

    /// Declares the application for this user, unless a package did it for everybody. Returns
    /// the directory that changed.
    pub(super) fn declare(&self, executable: &Path) -> io::Result<Option<&Path>> {
        if self.system.iter().any(|path| path.join(FILE_NAME).exists()) {
            return Ok(None);
        }
        let path = self.user.join(FILE_NAME);
        let content = entry(executable);
        if fs::read_to_string(&path).is_ok_and(|current| current == content) {
            return Ok(None);
        }
        fs::create_dir_all(&self.user)?;
        fs::write(path, content)?;
        Ok(Some(&self.user))
    }
}

/// The program to run again later.
pub(super) fn executable() -> io::Result<PathBuf> {
    Ok(lasting(env::current_exe()?, |name| env::var_os(name)))
}

/// The content of an `AppImage` is mounted somewhere else each time: the image itself stays. Its
/// variables are inherited by every program it starts, so they may be about another application.
fn lasting(program: PathBuf, variable: impl Fn(&str) -> Option<OsString>) -> PathBuf {
    match (variable("APPDIR"), variable("APPIMAGE")) {
        (Some(content), Some(image)) if program.starts_with(&content) => image.into(),
        _ => program,
    }
}

fn entry(executable: &Path) -> String {
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=Solstice\n\
         GenericName=Web Browser\n\
         GenericName[fr]=Navigateur web\n\
         Exec={} %U\n\
         Icon={name}\n\
         StartupWMClass={name}\n\
         StartupNotify=true\n\
         Terminal=false\n\
         Categories=Network;WebBrowser;\n\
         MimeType=text/html;application/xhtml+xml;x-scheme-handler/http;x-scheme-handler/https;\n",
        quoted(&executable.to_string_lossy()),
        name = crate::APPLICATION_NAME,
    )
}

/// An argument of `Exec`: quoted, then escaped as any other value of the file.
fn quoted(argument: &str) -> String {
    let mut text = String::from("\"");
    for character in argument.chars() {
        match character {
            '"' | '`' | '$' => text.extend(["\\\\", character.encode_utf8(&mut [0; 4])]),
            '\\' => text.push_str(r"\\\\"),
            '%' => text.push_str("%%"),
            // Has no place in a line; the entry will not work, but it will not lie either.
            '\n' | '\r' => {}
            _ => text.push(character),
        }
    }
    text.push('"');
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn directories(user: &Path, system: &Path) -> ApplicationDirectories {
        ApplicationDirectories::from_environment(|name| match name {
            "XDG_DATA_HOME" => Some(user.into()),
            "XDG_DATA_DIRS" => Some(system.into()),
            _ => None,
        })
        .unwrap()
    }

    #[test]
    fn the_application_is_declared_once_for_the_user() {
        let root = tempfile::tempdir().unwrap();
        let (user, system) = (root.path().join("user"), root.path().join("system"));
        let directories = directories(&user, &system);
        let changed = directories.declare(Path::new("/opt/solstice")).unwrap();
        assert_eq!(changed, Some(user.join("applications").as_path()));
        let content = fs::read_to_string(user.join("applications/solstice.desktop")).unwrap();
        assert!(content.contains("\nExec=\"/opt/solstice\" %U\n"));
        assert!(content.contains("x-scheme-handler/https;"));
        assert_eq!(
            directories.declare(Path::new("/opt/solstice")).unwrap(),
            None
        );
    }

    #[test]
    fn a_package_that_declared_the_application_is_left_alone() {
        let root = tempfile::tempdir().unwrap();
        let (user, system) = (root.path().join("user"), root.path().join("system"));
        fs::create_dir_all(system.join("applications")).unwrap();
        fs::write(system.join("applications").join(FILE_NAME), "").unwrap();
        let directories = directories(&user, &system);
        assert_eq!(
            directories.declare(Path::new("/opt/solstice")).unwrap(),
            None
        );
        assert!(!user.exists());
    }

    #[test]
    fn an_image_is_declared_rather_than_its_content() {
        let variable = |name: &str| match name {
            "APPDIR" => Some("/tmp/.mount_x".into()),
            "APPIMAGE" => Some("/home/ada/Solstice.AppImage".into()),
            _ => None,
        };
        let inside = PathBuf::from("/tmp/.mount_x/usr/bin/solstice");
        assert_eq!(
            lasting(inside, variable),
            Path::new("/home/ada/Solstice.AppImage")
        );
        // Started from a terminal that is itself an image.
        let outside = PathBuf::from("/usr/bin/solstice");
        assert_eq!(lasting(outside.clone(), variable), outside);
    }

    #[test]
    fn special_characters_of_the_path_are_escaped() {
        assert_eq!(quoted("/a b/100%"), "\"/a b/100%%\"");
        assert_eq!(quoted("/a$(x)"), r#""/a\\$(x)""#);
        assert_eq!(quoted(r"/a\b"), r#""/a\\\\b""#);
    }
}
