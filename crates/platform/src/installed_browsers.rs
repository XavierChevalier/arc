//! Browsers already used on this computer, from which bookmarks and history can be imported.

use serde_json::Value;
use solstice_application::features::import::ImportSource;
use solstice_domain::importing::ImportFormat;
use std::fs;
use std::path::{Path, PathBuf};

/// A browser, and where it may keep its profiles below the home directory.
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

/// The browsers of the Firefox family.
#[cfg(target_os = "linux")]
const KNOWN_FIREFOX: &[Known] = &[
    Known {
        name: "Firefox",
        places: &[
            ".mozilla/firefox",
            ".config/mozilla/firefox",
            "snap/firefox/common/.mozilla/firefox",
            ".var/app/org.mozilla.firefox/.mozilla/firefox",
        ],
    },
    Known {
        name: "LibreWolf",
        places: &[
            ".librewolf",
            ".var/app/io.gitlab.librewolf-community/.librewolf",
        ],
    },
    Known {
        name: "Waterfox",
        places: &[".waterfox"],
    },
];

#[cfg(target_os = "macos")]
const KNOWN_FIREFOX: &[Known] = &[
    Known {
        name: "Firefox",
        places: &["Library/Application Support/Firefox/Profiles"],
    },
    Known {
        name: "LibreWolf",
        places: &["Library/Application Support/librewolf/Profiles"],
    },
    Known {
        name: "Waterfox",
        places: &["Library/Application Support/Waterfox/Profiles"],
    },
];

/// The file where Arc keeps its spaces. Its Chromium bookmarks are empty.
const SIDEBAR: (&str, &str) = (
    "Arc",
    "Library/Application Support/Arc/StorableSidebar.json",
);
const SIDEBAR_HISTORY: &str = "Library/Application Support/Arc/User Data/Default/History";
const BOOKMARKS: &str = "Bookmarks";
const HISTORY: &str = "History";
const FIREFOX_PLACES: &str = "places.sqlite";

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
            history: Some(home.join(SIDEBAR_HISTORY)).filter(|path| path.is_file()),
        });
    }
    for browser in KNOWN {
        for place in browser.places {
            found.extend(chromium_profiles(browser.name, &home.join(place)));
        }
    }
    for browser in KNOWN_FIREFOX {
        for place in browser.places {
            found.extend(firefox_profiles(browser.name, &home.join(place)));
        }
    }
    found
}

/// One source per profile that has something to give.
fn chromium_profiles(browser: &str, directory: &Path) -> Vec<ImportSource> {
    let profiles = profiles_with(&[BOOKMARKS, HISTORY], directory);
    let names = profile_names(directory);
    let alone = profiles.len() == 1;
    let source = |profile: PathBuf| {
        let folder = profile.file_name().unwrap_or_default().to_string_lossy();
        let given = names
            .as_ref()
            .and_then(|names| names.get(&*folder)?.get("name")?.as_str())
            .filter(|name| !name.trim().is_empty());
        let name = name_of(browser, given.unwrap_or(&folder), alone);
        let present = |file: &str| Some(profile.join(file)).filter(|path| path.is_file());
        match (present(BOOKMARKS), present(HISTORY)) {
            (Some(path), history) => Some(ImportSource {
                name,
                path,
                format: ImportFormat::ChromiumBookmarks,
                history,
            }),
            (None, history) => Some(ImportSource {
                name,
                path: history?,
                format: ImportFormat::ChromiumHistory,
                history: None,
            }),
        }
    };
    profiles.into_iter().filter_map(source).collect()
}

fn firefox_profiles(browser: &str, directory: &Path) -> Vec<ImportSource> {
    let profiles = profiles_with(&[FIREFOX_PLACES], directory);
    let alone = profiles.len() == 1;
    let source = |profile: PathBuf| {
        let folder = profile.file_name().unwrap_or_default().to_string_lossy();
        // Their names follow a few random letters: `x3f9a1.default-release`.
        let given = folder.split_once('.').map_or(&*folder, |(_, name)| name);
        ImportSource {
            name: name_of(browser, given, alone),
            path: profile.join(FIREFOX_PLACES),
            format: ImportFormat::FirefoxPlaces,
            history: None,
        }
    };
    profiles.into_iter().map(source).collect()
}

fn name_of(browser: &str, profile: &str, alone: bool) -> String {
    if alone {
        browser.to_owned()
    } else {
        format!("{browser}, {profile}")
    }
}

/// The directories that hold one of these files.
fn profiles_with(files: &[&str], directory: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(directory) else {
        return Vec::new();
    };
    let has_one = |path: &PathBuf| files.iter().any(|file| path.join(file).is_file());
    let mut profiles: Vec<PathBuf> = entries
        .filter_map(|entry| Some(entry.ok()?.path()))
        // Some versions have a single profile, right there.
        .chain([directory.to_owned()])
        .filter(has_one)
        .collect();
    // The first profile has a name that sorts before those that follow it, "Profile 1" and so on.
    profiles.sort();
    profiles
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
        // A profile that was never used offers nothing.
        let empty = format!("{place}/Profile 1/Preferences");
        let home = home_with(&[(&bookmarks, "{}"), (&empty, "")]);
        let found = installed_browsers(home.path());
        assert_eq!(
            found,
            [ImportSource {
                name: "Google Chrome".into(),
                path: home.path().join(&bookmarks),
                format: ImportFormat::ChromiumBookmarks,
                history: None,
            }]
        );
    }

    #[test]
    fn a_profile_offers_its_history_with_or_without_bookmarks() {
        let place = KNOWN[0].places[0];
        let paths = [
            "Default/Bookmarks",
            "Default/History",
            "Profile 1/History",
            "Default/Cookies",
        ];
        let paths = paths.map(|path| format!("{place}/{path}"));
        let home = home_with(&[
            (&paths[0], "{}"),
            (&paths[1], ""),
            (&paths[2], ""),
            (&paths[3], ""),
        ]);
        let offered: Vec<_> = installed_browsers(home.path())
            .into_iter()
            .map(|source| (source.format, source.path, source.history))
            .collect();
        let path = |index: usize| home.path().join(&paths[index]);
        let expected = [
            (ImportFormat::ChromiumBookmarks, path(0), Some(path(1))),
            (ImportFormat::ChromiumHistory, path(2), None),
        ];
        assert_eq!(offered, expected);
    }

    #[test]
    fn profiles_of_the_other_family_are_offered_by_their_readable_name() {
        let place = KNOWN_FIREFOX[0].places[0];
        let first = format!("{place}/a1b2c3.default-release/places.sqlite");
        let second = format!("{place}/d4e5f6.work/places.sqlite");
        // Created by the browser, and never used.
        let unused = format!("{place}/g7h8i9.default/times.json");
        let home = home_with(&[(&first, ""), (&unused, "{}")]);
        assert_eq!(names(&home), ["Firefox"]);
        let home = home_with(&[(&first, ""), (&second, "")]);
        assert_eq!(names(&home), ["Firefox, default-release", "Firefox, work"]);
        let formats = installed_browsers(home.path());
        let formats = formats.iter().map(|source| source.format);
        assert!(formats.eq([ImportFormat::FirefoxPlaces; 2]));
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
