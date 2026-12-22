//! The application seen by the system: what Chromium and macOS look for by name is there.

use super::application::{self, FRAMEWORK, HELPERS, Parts};
use super::signing::{self, Rights};
use crate::chromium::Chromium;
use crate::product::{IDENTIFIER, NAME, VERSION};
use crate::tree::{Content, Tree};
use quick_xml::Reader;
use quick_xml::events::Event;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// A value of a property list.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Value {
    Text(String),
    Flag(bool),
    List(Vec<Value>),
    Dictionary(BTreeMap<String, Value>),
}

impl Value {
    fn read(plist: &str) -> Self {
        let mut reader = Reader::from_str(plist);
        reader.config_mut().trim_text(true);
        loop {
            match reader.read_event().unwrap() {
                Event::Start(tag) if tag.name().as_ref() == b"plist" => break,
                Event::Eof => panic!("not a property list"),
                _ => {}
            }
        }
        Self::next(&mut reader).unwrap()
    }

    /// `None` at the end of a list or of a dictionary.
    fn next(reader: &mut Reader<&[u8]>) -> Option<Self> {
        match reader.read_event().unwrap() {
            Event::Empty(tag) => Some(Self::Flag(tag.name().as_ref() == b"true")),
            Event::Start(tag) => Some(match tag.name().as_ref() {
                b"dict" => {
                    let mut entries = BTreeMap::new();
                    while let Some(key) = Self::next(reader) {
                        let value = Self::next(reader).unwrap();
                        let twice = entries.insert(key.text().to_owned(), value);
                        assert!(twice.is_none(), "{} is there twice", key.text());
                    }
                    Self::Dictionary(entries)
                }
                b"array" => Self::List(std::iter::from_fn(|| Self::next(reader)).collect()),
                b"key" | b"string" => Self::Text(
                    reader
                        .read_text(tag.name())
                        .unwrap()
                        .decode()
                        .unwrap()
                        .into_owned(),
                ),
                other => panic!("{} is not expected", String::from_utf8_lossy(other)),
            }),
            Event::End(_) => None,
            other => panic!("{other:?}"),
        }
    }

    fn get(&self, key: &str) -> &Self {
        match self {
            Self::Dictionary(entries) => entries.get(key).unwrap_or_else(|| panic!("no {key}")),
            other => panic!("{other:?} has no keys"),
        }
    }

    fn keys(&self) -> Vec<&str> {
        match self {
            Self::Dictionary(entries) => entries.keys().map(String::as_str).collect(),
            other => panic!("{other:?} has no keys"),
        }
    }

    fn text(&self) -> &str {
        match self {
            Self::Text(text) => text,
            other => panic!("{other:?} is not a text"),
        }
    }

    fn texts(&self) -> Vec<&str> {
        match self {
            Self::List(values) => values.iter().map(Self::text).collect(),
            other => panic!("{other:?} is not a list"),
        }
    }

    fn first(&self) -> &Self {
        match self {
            Self::List(values) => &values[0],
            other => panic!("{other:?} is not a list"),
        }
    }
}

fn made() -> Tree {
    let place = tempfile::tempdir().unwrap();
    let framework = place.path().join(FRAMEWORK);
    for directory in ["Libraries", "Resources"] {
        fs::create_dir_all(framework.join(directory)).unwrap();
    }
    for name in [
        "Chromium Embedded Framework",
        "Libraries/libEGL.dylib",
        "Resources/Info.plist",
    ] {
        fs::write(framework.join(name), "").unwrap();
    }
    application::application(Parts {
        program: Path::new("/target/release/solstice"),
        helper: Path::new("/target/release/solstice-helper"),
        chromium: &Chromium::at(place.path()),
        icon: b"icon",
        licences: "licences of the libraries",
    })
    .unwrap()
}

fn content(tree: &Tree, path: &str) -> Content {
    let found = tree.entries().find(|(known, _)| *known == Path::new(path));
    found
        .unwrap_or_else(|| panic!("no {path}"))
        .1
        .content
        .clone()
}

fn text(tree: &Tree, path: &str) -> String {
    match content(tree, path) {
        Content::Bytes(bytes) => String::from_utf8(bytes).unwrap(),
        other => panic!("{path} is {other:?}"),
    }
}

fn information(tree: &Tree) -> Value {
    Value::read(&text(tree, "Contents/Info.plist"))
}

/// Keys and texts of a file of translations.
fn translations(tree: &Tree, language: &str) -> BTreeMap<String, String> {
    let path = format!("Contents/Resources/{language}.lproj/InfoPlist.strings");
    let words = text(tree, &path);
    let lines = words.lines().filter(|line| line.starts_with('"'));
    lines
        .map(|line| {
            let parts: Vec<&str> = line.split('"').collect();
            assert_eq!((parts[2], parts[4]), (" = ", ";"), "{line}");
            (parts[1].to_owned(), parts[3].to_owned())
        })
        .collect()
}

#[test]
fn the_application_names_the_program_and_the_icon_it_holds() {
    let tree = made();
    let information = information(&tree);
    let program = information.get("CFBundleExecutable").text();
    content(&tree, &format!("Contents/MacOS/{program}"));
    let icon = information.get("CFBundleIconFile").text();
    content(&tree, &format!("Contents/Resources/{icon}"));
    assert_eq!(information.get("CFBundleIdentifier").text(), IDENTIFIER);
    assert_eq!(information.get("CFBundleVersion").text(), VERSION);
    assert_eq!(
        *information.get("NSHighResolutionCapable"),
        Value::Flag(true)
    );
}

#[test]
fn the_system_can_make_it_the_default_browser() {
    let information = information(&made());
    let addresses = information.get("CFBundleURLTypes").first();
    assert_eq!(
        addresses.get("CFBundleURLSchemes").texts(),
        ["http", "https"]
    );
    let documents = information.get("CFBundleDocumentTypes").first();
    let kinds = documents.get("LSItemContentTypes").texts();
    assert!(kinds.contains(&"public.html"));
}

#[test]
fn the_five_helpers_bear_the_names_that_chromium_builds() {
    let tree = made();
    let mut identifiers = Vec::new();
    for kind in ["", " (Alerts)", " (GPU)", " (Plugin)", " (Renderer)"] {
        let name = format!("{NAME} Helper{kind}");
        let contents = format!("Contents/Frameworks/{name}.app/Contents");
        content(&tree, &format!("{contents}/MacOS/{name}"));
        let information = Value::read(&text(&tree, &format!("{contents}/Info.plist")));
        assert_eq!(information.get("CFBundleExecutable").text(), name);
        // Otherwise each process would show up in the Dock.
        assert_eq!(*information.get("LSUIElement"), Value::Flag(true));
        identifiers.push(information.get("CFBundleIdentifier").text().to_owned());
    }
    identifiers.sort();
    identifiers.dedup();
    assert_eq!(identifiers.len(), HELPERS.len());
    assert!(identifiers.iter().all(|name| name.starts_with(IDENTIFIER)));
}

/// Chromium looks for its files at the top of the framework, but the system signs a version of it.
#[test]
fn the_framework_is_a_version_with_links_to_it() {
    let tree = made();
    let framework = format!("Contents/Frameworks/{FRAMEWORK}");
    let link = |name: &str| match content(&tree, &format!("{framework}/{name}")) {
        Content::Link(target) => target,
        other => panic!("{name} is {other:?}"),
    };
    assert_eq!(link("Versions/Current"), Path::new("A"));
    for name in ["Chromium Embedded Framework", "Libraries", "Resources"] {
        assert_eq!(link(name), Path::new("Versions/Current").join(name));
    }
    for name in [
        "Chromium Embedded Framework",
        "Libraries/libEGL.dylib",
        "Resources/Info.plist",
    ] {
        content(&tree, &format!("{framework}/Versions/A/{name}"));
    }
    let versions = format!("{framework}/Versions");
    let loose = tree.entries().filter(|(path, entry)| {
        let beside = path.starts_with(&framework) && !path.starts_with(&versions);
        beside && !matches!(entry.content, Content::Link(_))
    });
    assert_eq!(
        loose.count(),
        0,
        "a file beside the versions breaks the signature"
    );
}

/// macOS ends a program that asks for a device without saying why.
#[test]
fn every_right_to_a_device_comes_with_its_reason() {
    let (_, rights) = Rights::Devices.file().unwrap();
    let rights = Value::read(rights);
    let information = information(&made());
    for (right, reason) in [
        ("device.camera", "NSCameraUsageDescription"),
        ("device.audio-input", "NSMicrophoneUsageDescription"),
        ("device.bluetooth", "NSBluetoothAlwaysUsageDescription"),
        (
            "personal-information.location",
            "NSLocationUsageDescription",
        ),
    ] {
        let right = format!("com.apple.security.{right}");
        assert_eq!(*rights.get(&right), Value::Flag(true));
        assert!(!information.get(reason).text().is_empty());
    }
    assert_eq!(rights.keys().len(), 4, "no other right is asked");
}

#[test]
fn every_reason_is_written_in_english_and_in_french() {
    let tree = made();
    let information = information(&tree);
    let (english, french) = (translations(&tree, "en"), translations(&tree, "fr"));
    let keys = information.keys();
    let reasons = keys.iter().filter(|key| key.ends_with("UsageDescription"));
    for reason in reasons {
        assert_eq!(information.get(reason).text(), english[*reason]);
        assert_ne!(english[*reason], french[*reason]);
    }
    assert!(english.keys().eq(french.keys()));
}

#[test]
fn what_is_inside_is_signed_before_what_holds_it() {
    let steps = signing::steps(&made());
    for (index, step) in steps.iter().enumerate() {
        let holds = |later: &signing::Step| Path::new(&later.path).starts_with(&step.path);
        let forgotten = steps[index + 1..].iter().find(|later| holds(later));
        assert_eq!(
            forgotten, None,
            "would break the signature of {}",
            step.path
        );
    }
    assert!(steps[0].path.ends_with("libEGL.dylib"));
    assert_eq!(steps.last().unwrap().path, "", "the application comes last");
}

#[test]
fn only_the_processes_that_compile_may_do_so() {
    let steps = signing::steps(&made());
    let compilers: Vec<_> = steps
        .iter()
        .filter(|step| step.rights == Rights::Compile)
        .map(|step| step.path.rsplit('/').next().unwrap())
        .collect();
    assert_eq!(
        compilers,
        [
            "Solstice Helper (GPU).app",
            "Solstice Helper (Renderer).app"
        ]
    );
    let (_, rights) = Rights::Compile.file().unwrap();
    assert_eq!(
        Value::read(rights).keys(),
        ["com.apple.security.cs.allow-jit"]
    );
}

#[test]
fn the_hardened_runtime_comes_with_an_identity() {
    let nobody = signing::arguments(None, None);
    assert_eq!(nobody, ["--force", "--sign", "-"]);
    let somebody = signing::arguments(Some("Ada"), Some(Path::new("rights.plist")));
    assert_eq!(
        somebody,
        [
            "--force",
            "--sign",
            "Ada",
            "--timestamp",
            "--options",
            "runtime",
            "--entitlements",
            "rights.plist"
        ]
    );
}
