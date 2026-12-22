//! What dependencies do not show: a clock read by a rule, an `unsafe` block where none belongs, a
//! file that has become too long.

use crate::failure::{Failure, Result};
use std::fs;
use std::path::{Path, PathBuf};

/// The crates whose result depends on nothing but what they are given.
const WITHOUT_HIDDEN_INPUTS: &[&str] = &[
    "solstice-domain",
    "solstice-application",
    "solstice-ui",
    "solstice-views",
];
const WITH_UNSAFE_CODE: &[&str] = &["solstice-engine", "solstice-platform"];
/// "Files stay under 400 lines."
const LONGEST_FILE: usize = 399;

/// Ways to learn something nobody passed. Methods of `Path` need no import to look at the disk.
const HIDDEN_INPUTS: &[&str] = &[
    "SystemTime",
    "Instant::now",
    "std::env",
    "std::fs",
    "std::process",
    "TcpStream",
    "UdpSocket",
    "ToSocketAddrs",
    "thread::spawn",
    "thread::sleep",
    "thread_local!",
    "static mut",
    "RandomState",
    ".exists()",
    ".is_file()",
    ".is_dir()",
    ".metadata()",
    ".read_dir()",
    ".canonicalize()",
    // Groups that could hide one of the above.
    "std::{",
];
/// Their order changes at each launch: sorted collections cost little more. The toolkit has a map of
/// its own, whose order is always the same.
const UNORDERED: &[&str] = &["HashMap", "HashSet"];
const WITH_ITS_OWN_MAP: &str = "solstice-ui";

/// Where the words of the interface are.
const WORDS: &str = "crates/views/src/words";

/// A file of a crate, its path from the root of the repository.
pub(crate) struct Source<'a> {
    pub(crate) package: &'a str,
    pub(crate) path: &'a Path,
    pub(crate) text: &'a str,
}

pub(crate) fn violations(source: &Source<'_>) -> Vec<String> {
    let mut found = Vec::new();
    let place = source.path.display();
    let length = source.text.lines().count();
    if length > LONGEST_FILE {
        found.push(format!("{place} has {length} lines: split it"));
    }
    // Tests and measures outside `src` may look at a clock or at a reference picture.
    let is_product = source
        .path
        .components()
        .any(|part| part.as_os_str() == "src");
    let forbidden = if is_product {
        forbidden(source.package)
    } else {
        Vec::new()
    };
    let may_be_unsafe = WITH_UNSAFE_CODE.contains(&source.package);
    for (number, line) in source.text.lines().enumerate() {
        let code = without_texts(line);
        let code = code.split("//").next().unwrap_or_default();
        let mut report = |what: String| found.push(format!("{place}:{}: {what}", number + 1));
        for input in forbidden.iter().filter(|input| code.contains(**input)) {
            report(format!("`{input}` is a hidden input: pass it in"));
        }
        if source.path.starts_with(WORDS) && has_loose_punctuation(line) {
            report("a line could break before this sign: put `\\u{a0}` there".into());
        }
        let lifts_the_lint = code.contains("(unsafe_code") || code.trim() == "unsafe_code,";
        if !may_be_unsafe && lifts_the_lint {
            report("`unsafe` belongs to the engine and to the platform".into());
        }
    }
    found
}

/// What a line says between quotes is not what it does.
fn without_texts(line: &str) -> String {
    line.split('"').step_by(2).collect::<Vec<_>>().join("\"\"")
}

/// French puts a space before some signs, which must never begin a line.
fn has_loose_punctuation(line: &str) -> bool {
    let texts = line.split('"').skip(1).step_by(2);
    texts.into_iter().any(|text| {
        text.contains("« ")
            || text.match_indices(' ').any(|(at, _)| {
                let mut after = text[at + 1..].chars();
                after.next().is_some_and(|sign| ":;!?»%".contains(sign))
                    && after.next().is_none_or(|next| next == ' ')
            })
    })
}

fn forbidden(package: &str) -> Vec<&'static str> {
    if !WITHOUT_HIDDEN_INPUTS.contains(&package) {
        return Vec::new();
    }
    let unordered = UNORDERED.iter().filter(|_| package != WITH_ITS_OWN_MAP);
    HIDDEN_INPUTS.iter().chain(unordered).copied().collect()
}

/// The lints are the same for everybody, but each crate has to ask for them.
fn follows_the_lints(manifest: &str) -> bool {
    let mut lines = manifest.lines().map(str::trim);
    lines.any(|line| line == "[lints]") && lines.next() == Some("workspace = true")
}

/// Reads the manifest and every source of a crate, tests included.
pub(crate) fn check(package: &str, manifest: &Path, root: &Path) -> Result<Vec<String>> {
    let mut found = Vec::new();
    let text = fs::read_to_string(manifest).map_err(Failure::at(manifest))?;
    if !follows_the_lints(&text) {
        found.push(format!(
            "{package} does not follow the lints of the workspace"
        ));
    }
    let directory = manifest.parent().unwrap_or(root);
    for path in rust_files(directory)? {
        let text = fs::read_to_string(&path).map_err(Failure::at(&path))?;
        found.extend(violations(&Source {
            package,
            path: path.strip_prefix(root).unwrap_or(&path),
            text: &text,
        }));
    }
    Ok(found)
}

/// In order, so that the report is always the same.
fn rust_files(directory: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    let mut waiting = vec![directory.to_owned()];
    while let Some(directory) = waiting.pop() {
        for entry in fs::read_dir(&directory).map_err(Failure::at(&directory))? {
            let path = entry.map_err(Failure::at(&directory))?.path();
            if path.is_dir() {
                waiting.push(path);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                files.push(path);
            }
        }
    }
    files.sort();
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(package: &str, text: &str) -> Vec<String> {
        violations(&Source {
            package,
            path: Path::new("src/lib.rs"),
            text,
        })
    }

    #[test]
    fn a_rule_that_reads_a_clock_is_reported_with_its_place() {
        let text = "//! Rules.\nfn now() { std::time::SystemTime::now(); }";
        assert_eq!(
            found("solstice-domain", text),
            ["src/lib.rs:2: `SystemTime` is a hidden input: pass it in"]
        );
    }

    #[test]
    fn a_glance_at_the_disk_needs_no_import_and_is_reported_all_the_same() {
        assert_eq!(found("solstice-application", "path.exists()").len(), 1);
    }

    #[test]
    fn a_collection_without_order_is_reported_except_in_the_toolkit() {
        let text = "use std::collections::HashMap;";
        assert_eq!(found("solstice-views", text).len(), 1);
        assert!(found("solstice-ui", text).is_empty());
    }

    #[test]
    fn adapters_may_look_at_the_world_and_comments_may_talk_about_it() {
        assert!(found("solstice-storage", "use std::fs;").is_empty());
        assert!(found("solstice-domain", "// Not `std::fs`.").is_empty());
    }

    #[test]
    fn a_text_may_name_what_a_rule_may_not_do() {
        let text = "let place = \"std::env\"; // see https://example.com/";
        assert!(found("solstice-domain", text).is_empty());
        let after = "let place = \"a\".into(); let home = std::env::var(\"HOME\");";
        assert_eq!(found("solstice-domain", after).len(), 1);
    }

    #[test]
    fn a_measure_beside_the_rules_may_read_a_clock() {
        let text = "let start = Instant::now();";
        let measure = Source {
            package: "solstice-application",
            path: Path::new("crates/application/examples/timing.rs"),
            text,
        };
        assert!(violations(&measure).is_empty());
        assert_eq!(found("solstice-application", text).len(), 1);
    }

    #[test]
    fn a_lint_on_unsafe_code_is_lifted_only_next_to_the_system() {
        let text = "#[expect(unsafe_code, reason = \"fast\")]";
        assert_eq!(found("solstice-render", text).len(), 1);
        let on_lines = "#![expect(\n    unsafe_code,\n    reason = \"fast\"\n)]";
        assert_eq!(found("solstice-render", on_lines).len(), 1);
        assert!(found("solstice-engine", text).is_empty());
    }

    #[test]
    fn a_sign_that_could_begin_a_line_is_reported_among_the_words() {
        let words = |text| {
            violations(&Source {
                package: "solstice-views",
                path: &Path::new(WORDS).join("sidebar.rs"),
                text,
            })
        };
        assert_eq!(words("    ask => \"Sure?\" | \"Sûr ?\";").len(), 1);
        assert_eq!(words("    quoted => \"« oui\u{a0}»\";").len(), 1);
        assert!(words("    ask => \"Sure?\" | \"Sûr\\u{a0}?\";").is_empty());
        assert!(words("let rest = minutes % 60;").is_empty());
    }

    #[test]
    fn a_file_is_reported_from_its_four_hundredth_line() {
        assert!(found("xtask", &"\n".repeat(399)).is_empty());
        assert_eq!(found("xtask", &"\n".repeat(400)).len(), 1);
    }

    #[test]
    fn a_crate_has_to_ask_for_the_lints() {
        assert!(follows_the_lints(
            "[package]\n\n[lints]\nworkspace = true\n"
        ));
        assert!(!follows_the_lints("[package]\nedition.workspace = true\n"));
        assert!(!follows_the_lints(
            "[lints]\nrust.unsafe_code = \"allow\"\n"
        ));
    }

    #[test]
    fn every_directory_of_a_crate_is_read() {
        let place = tempfile::tempdir().unwrap();
        let manifest = place.path().join("Cargo.toml");
        fs::write(&manifest, "[lints]\nworkspace = true\n").unwrap();
        fs::create_dir_all(place.path().join("src/deep")).unwrap();
        fs::write(
            place.path().join("src/deep/clock.rs"),
            "std::env::var(name)",
        )
        .unwrap();
        assert_eq!(
            check("solstice-domain", &manifest, place.path()).unwrap(),
            ["src/deep/clock.rs:1: `std::env` is a hidden input: pass it in"]
        );
    }
}
