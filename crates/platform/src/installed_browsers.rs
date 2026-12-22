//! Browsers already used on this computer, from which bookmarks can be imported.

use serde_json::Value;
use solstice_application::features::import::ImportSource;
use solstice_domain::importing::ImportFormat;
use std::fs;
use std::path::{Path, PathBuf};

/// A browser of the Chromium family, and where it may keep its profiles below the home directory.
struct Known {
    name: &'static str,
    places: &'static [&'static str],
}

#[cfg(target_os = "linux")]
const KNOWN: &[Known] = &[
    Known {
        name: "Google Chrome",
        places: &[
            ".config/google-chrome",
            ".var/app/com.google.Chrome/config/google-chrome",
        ],
    },
    Known {
        name: "Chromium",
        places: &[
            ".config/chromium",
            "snap/chromium/common/chromium",
            ".var/app/org.chromium.Chromium/config/chromium",
        ],
    },
    Known {
        name: "Brave",
        places: &[
            ".config/BraveSoftware/Brave-Browser",
            "snap/brave/current/.config/BraveSoftware/Brave-Browser",
            ".var/app/com.brave.Browser/config/BraveSoftware/Brave-Browser",
        ],
    },
    Known {
        name: "Microsoft Edge",
        places: &[
            ".config/microsoft-edge",
            ".var/app/com.microsoft.Edge/config/microsoft-edge",
        ],
    },
    Known {
        name: "Vivaldi",
        places: &[
            ".config/vivaldi",
            ".var/app/com.vivaldi.Vivaldi/config/vivaldi",
        ],
    },
    Known {
        name: "Opera",
        places: &[
            ".config/opera",
            "snap/opera/current/.config/opera",
            ".var/app/com.opera.Opera/config/opera",
        ],
    },
];

#[cfg(target_os = "macos")]
const KNOWN: &[Known] = &[
    Known {
        name: "Google Chrome",
        places: &["Library/Application Support/Google/Chrome"],
    },
    Known {
        name: "Chromium",
        places: &["Library/Application Support/Chromium"],
    },
    Known {
        name: "Brave",
        places: &["Library/Application Support/BraveSoftware/Brave-Browser"],
    },
    Known {
        name: "Microsoft Edge",
        places: &["Library/Application Support/Microsoft Edge"],
    },
    Known {
        name: "Vivaldi",
        places: &["Library/Application Support/Vivaldi"],
    },
    Known {
        name: "Opera",
        places: &["Library/Application Support/com.operasoftware.Opera"],
    },
];

/// The file where Arc keeps its spaces. Its Chromium bookmarks are empty.
const SIDEBAR: (&str, &str) = (
    "Arc",
    "Library/Application Support/Arc/StorableSidebar.json",
);
const BOOKMARKS: &str = "Bookmarks";

/// What can be imported from the browsers of this home directory. Only looks at names: the files
/// are read when the user asks for it.
pub fn installed_browsers(home: &Path) -> Vec<ImportSource> {
    let mut found = Vec::new();
    let sidebar = home.join(SIDEBAR.1);
    if sidebar.is_file() {
        found.push(ImportSource {
            name: SIDEBAR.0.into(),
            path: sidebar,
            format: ImportFormat::SidebarJson,
        });
    }
    for browser in KNOWN {
        for place in browser.places {
            found.extend(profiles(browser.name, &home.join(place)));
        }
    }
    found
}

/// One source per profile that has bookmarks.
fn profiles(browser: &str, directory: &Path) -> Vec<ImportSource> {
    let Ok(entries) = fs::read_dir(directory) else {
        return Vec::new();
    };
    let mut with_bookmarks: Vec<PathBuf> = entries
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.join(BOOKMARKS).is_file())
        .collect();
    // Some versions have a single profile, right there.
    if directory.join(BOOKMARKS).is_file() {
        with_bookmarks.push(directory.into());
    }
    // The first profile has a name that sorts before those that follow it, "Profile 1" and so on.
    with_bookmarks.sort();
    let names = profile_names(directory);
    let alone = with_bookmarks.len() == 1;
    let source = |profile: PathBuf| {
        let folder = profile.file_name().unwrap_or_default().to_string_lossy();
        let name = if alone {
            browser.to_owned()
        } else {
            let profile = names
                .as_ref()
                .and_then(|names| names.get(&*folder)?.get("name")?.as_str())
                .filter(|name| !name.trim().is_empty())
                .unwrap_or(&folder);
            format!("{browser}, {profile}")
        };
        ImportSource {
            name,
            path: profile.join(BOOKMARKS),
            format: ImportFormat::ChromiumBookmarks,
        }
    };
    with_bookmarks.into_iter().map(source).collect()
}

/// The names given by the user to the profiles, by folder.
fn profile_names(directory: &Path) -> Option<Value> {
    let state = fs::read(directory.join("Local State")).ok()?;
    let mut state: Value = serde_json::from_slice(&state).ok()?;
    Some(state.pointer_mut("/profile/info_cache")?.take())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home_with(files: &[(&str, &str)]) -> tempfile::TempDir {
        let home = tempfile::tempdir().unwrap();
        for (path, content) in files {
            let path = home.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        }
        home
    }

    fn names(home: &tempfile::TempDir) -> Vec<String> {
        let found = installed_browsers(home.path());
        found.into_iter().map(|source| source.name).collect()
    }

    #[test]
    fn a_home_without_browsers_has_nothing_to_import() {
        assert!(names(&home_with(&[])).is_empty());
    }

    #[test]
    fn a_browser_with_a_single_profile_goes_by_its_name() {
        let place = KNOWN[0].places[0];
        let bookmarks = format!("{place}/Default/Bookmarks");
        // A profile that never had a bookmark offers nothing.
        let empty = format!("{place}/Profile 1/History");
        let home = home_with(&[(&bookmarks, "{}"), (&empty, "")]);
        let found = installed_browsers(home.path());
        assert_eq!(
            found,
            [ImportSource {
                name: "Google Chrome".into(),
                path: home.path().join(&bookmarks),
                format: ImportFormat::ChromiumBookmarks,
            }]
        );
    }

    #[test]
    fn profiles_are_told_apart_by_the_names_their_user_gave_them() {
        let place = KNOWN[0].places[0];
        let names_file = r#"{"profile": {"info_cache": {
            "Default": {"name": "Ada"}, "Profile 1": {"name": " "}}}}"#;
        let home = home_with(&[
            (&format!("{place}/Local State"), names_file),
            (&format!("{place}/Profile 1/Bookmarks"), "{}"),
            (&format!("{place}/Default/Bookmarks"), "{}"),
        ]);
        let expected = ["Google Chrome, Ada", "Google Chrome, Profile 1"];
        assert_eq!(names(&home), expected);
    }

    #[test]
    fn spaces_are_offered_next_to_bookmarks() {
        let home = home_with(&[(SIDEBAR.1, "{}")]);
        let found = installed_browsers(home.path());
        assert_eq!(found[0].format, ImportFormat::SidebarJson);
    }
}
