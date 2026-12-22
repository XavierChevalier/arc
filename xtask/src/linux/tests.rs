//! The packages seen from outside: every reference that a system follows must lead somewhere.

use super::installation::{self, Parts};
use super::{Chromium, Icon, image};
use crate::chromium::tests::distribution;
use crate::product::{IDENTIFIER, PROGRAM};
use crate::tree::{Content, Tree};
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

struct Made {
    tree: Tree,
    _chromium: tempfile::TempDir,
}

fn installed() -> Made {
    let place = tempfile::tempdir().unwrap();
    let chromium: Chromium = distribution(place.path());
    let lighter = place.path().join("lighter");
    std::fs::create_dir(&lighter).unwrap();
    std::fs::write(lighter.join("libcef.so"), "lighter").unwrap();
    let tree = installation::installation(Parts {
        program: Path::new("/target/release/solstice"),
        chromium: &chromium,
        libraries: &lighter,
        icon: &Icon::of_the_brand().unwrap(),
        licences: "licences of the libraries",
        date: "2026-12-21",
    })
    .unwrap();
    Made {
        tree,
        _chromium: place,
    }
}

fn contents(tree: &Tree) -> BTreeMap<&Path, &Content> {
    tree.entries()
        .map(|(path, entry)| (path, &entry.content))
        .collect()
}

fn text(tree: &Tree, path: &str) -> String {
    match contents(tree)[Path::new(path)] {
        Content::Bytes(bytes) => String::from_utf8(bytes.clone()).unwrap(),
        other => panic!("{path} is {other:?}"),
    }
}

/// Where a link leads inside the tree.
fn followed(link: &Path, target: &Path) -> PathBuf {
    let mut path = link.parent().unwrap().to_owned();
    for part in target.components() {
        match part {
            Component::ParentDir => assert!(path.pop(), "{} leaves the package", link.display()),
            Component::Normal(name) => path.push(name),
            other => panic!("{other:?} is not relative"),
        }
    }
    path
}

fn assert_links_lead_somewhere(tree: &Tree) {
    let contents = contents(tree);
    let mut links = 0;
    for (path, content) in &contents {
        if let Content::Link(target) = content {
            let target = followed(path, target);
            assert!(
                contents.contains_key(target.as_path()),
                "{}",
                path.display()
            );
            links += 1;
        }
    }
    assert!(links > 0);
}

/// Values of the keys of the desktop entry, translations included.
fn desktop_entry(tree: &Tree) -> BTreeMap<String, String> {
    text(tree, "share/applications/solstice.desktop")
        .lines()
        .filter_map(|line| line.split_once('='))
        .map(|(key, value)| (key.to_owned(), value.to_owned()))
        .collect()
}

#[test]
fn the_program_and_chromium_share_a_directory_that_can_be_moved() {
    let made = installed();
    let contents = contents(&made.tree);
    for name in ["solstice", "libcef.so", "chrome-sandbox", "locales/fr.pak"] {
        let path = Path::new("lib/solstice").join(name);
        assert!(contents.contains_key(path.as_path()), "{name}");
    }
    assert_links_lead_somewhere(&made.tree);
}

#[test]
fn libraries_are_taken_in_their_lighter_form_when_there_is_one() {
    let made = installed();
    let contents = contents(&made.tree);
    let source = |name: &str| match contents[Path::new("lib/solstice").join(name).as_path()] {
        Content::File(source) => source.parent().unwrap().ends_with("lighter"),
        other => panic!("{other:?}"),
    };
    assert!(source("libcef.so"));
    assert!(!source("libvulkan.so.1"));
}

#[test]
fn the_desktop_entry_starts_the_program_and_shows_its_icon() {
    let made = installed();
    let entry = desktop_entry(&made.tree);
    let contents = contents(&made.tree);
    let program = entry["Exec"].strip_suffix(" %U").unwrap();
    assert!(contents.contains_key(Path::new("bin").join(program).as_path()));
    for size in ["16x16", "48x48", "256x256"] {
        let icon = format!("share/icons/hicolor/{size}/apps/{}.png", entry["Icon"]);
        assert!(contents.contains_key(Path::new(&icon)), "{icon}");
    }
    let symbolic = format!(
        "share/icons/hicolor/symbolic/apps/{}-symbolic.svg",
        entry["Icon"]
    );
    assert!(contents.contains_key(Path::new(&symbolic)));
    // Desktops recognise the windows by this name, which is the one they are given.
    assert_eq!(entry["StartupWMClass"], PROGRAM);
}

#[test]
fn the_desktop_can_make_it_the_default_browser() {
    let made = installed();
    let kinds = &desktop_entry(&made.tree)["MimeType"];
    for kind in [
        "text/html",
        "x-scheme-handler/http",
        "x-scheme-handler/https",
    ] {
        assert!(kinds.split(';').any(|known| known == kind), "{kind}");
    }
}

#[test]
fn what_users_read_exists_in_french() {
    let made = installed();
    let entry = desktop_entry(&made.tree);
    for key in ["GenericName", "Comment", "Keywords"] {
        let french = entry.get(&format!("{key}[fr]"));
        assert!(french.is_some_and(|french| *french != entry[key]), "{key}");
    }
}

#[test]
fn software_centres_find_the_application_behind_its_presentation() {
    let made = installed();
    let presentation = text(
        &made.tree,
        &format!("share/metainfo/{IDENTIFIER}.metainfo.xml"),
    );
    let mut reader = quick_xml::Reader::from_str(&presentation);
    let mut texts = BTreeMap::new();
    let mut open = Vec::new();
    loop {
        match reader.read_event().unwrap() {
            quick_xml::events::Event::Start(tag) => {
                open.push(String::from_utf8(tag.name().as_ref().to_vec()).unwrap());
            }
            quick_xml::events::Event::End(_) => drop(open.pop()),
            quick_xml::events::Event::Text(text) => {
                texts.insert(open.join("/"), text.decode().unwrap().trim().to_owned());
            }
            quick_xml::events::Event::Eof => break,
            _ => {}
        }
    }
    assert_eq!(texts["component/id"], IDENTIFIER);
    let entry = format!("share/applications/{}", texts["component/launchable"]);
    assert!(contents(&made.tree).contains_key(Path::new(&entry)));
}

#[test]
fn every_package_carries_the_licences_of_others() {
    let made = installed();
    assert_eq!(
        text(&made.tree, "share/doc/solstice/THIRD-PARTY.txt"),
        "licences of the libraries"
    );
    let contents = contents(&made.tree);
    for name in ["copyright", "CHROMIUM-LICENSE.txt", "CHROMIUM-CREDITS.html"] {
        let path = Path::new("share/doc/solstice").join(name);
        assert!(contents.contains_key(path.as_path()), "{name}");
    }
}

#[test]
fn an_image_has_at_its_top_what_the_tools_look_for() {
    let image = image::image(&installed().tree);
    let contents = contents(&image);
    for name in ["AppRun", "solstice.desktop", "solstice.png", ".DirIcon"] {
        assert!(contents.contains_key(Path::new(name)), "{name}");
    }
    assert_links_lead_somewhere(&image);
}
