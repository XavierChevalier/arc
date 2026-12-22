//! Names of downloaded files. The server proposes; nothing it says may escape the download
//! folder, hide the file, or disguise what it is.

use std::collections::BTreeSet;

/// File systems allow 255 bytes. The margin leaves room for " (2)" and for the suffix of a
/// download in progress.
const MAX_BYTES: usize = 220;
const MAX_EXTENSION_BYTES: usize = 24;
const FALLBACK: &str = "download";

/// Device names of Windows: such a file could not be copied to a shared disk.
const RESERVED: [&str; 4] = ["con", "prn", "aux", "nul"];
const RESERVED_NUMBERED: [&str; 2] = ["com", "lpt"];

/// Extensions that may come before the last one: `archive.tar.gz`, and the `invoice.pdf.exe`
/// trick, which must stay in plain sight.
const INNER_EXTENSIONS: [&str; 26] = [
    "tar", "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "odt", "ods", "odp", "rtf", "txt",
    "csv", "jpg", "jpeg", "png", "gif", "webp", "heic", "mp3", "mp4", "mov", "mkv", "html", "zip",
];

/// Makes a proposed name safe to create, changing as little as possible. Never empty.
pub fn sanitize_file_name(proposed: &str) -> String {
    let visible = collapse_spaces(proposed.chars().filter_map(portable));
    let name = trim(&shorten(trim(&visible))).to_owned();
    // Spaces before the last dot push the real extension out of sight: "photo.png      .sh".
    let (stem, extension) = split_extension(&name);
    let name = format!("{}{extension}", stem.trim_end());
    if name.is_empty() {
        FALLBACK.into()
    } else if is_reserved(&name) {
        format!("_{name}")
    } else {
        name
    }
}

/// `name`, or `name (2)`, `name (3)`… when it is taken. Names that differ only by case count as
/// the same, as they do on a Mac.
pub fn unique_file_name<S: AsRef<str>>(
    name: &str,
    existing: impl IntoIterator<Item = S>,
) -> String {
    let taken: BTreeSet<String> = existing
        .into_iter()
        .map(|name| name.as_ref().to_lowercase())
        .collect();
    if !taken.contains(&name.to_lowercase()) {
        return name.into();
    }
    let (stem, extensions) = split_extensions(name);
    let (base, first) = numbered(stem);
    // One more candidate than there are names: at least one is free.
    (0..=taken.len() as u64)
        .map(|offset| format!("{base} ({}){extensions}", first.saturating_add(offset)))
        .find(|candidate| !taken.contains(&candidate.to_lowercase()))
        .unwrap_or_else(|| format!("{name} ({})", taken.len()))
}

/// The last extension in lower case, without its dot.
pub(super) fn extension(name: &str) -> Option<String> {
    let (_, extension) = split_extension(name);
    extension.strip_prefix('.').map(str::to_lowercase)
}

/// Leading dots hide a file; trailing dots and spaces are lost on other systems.
fn trim(name: &str) -> &str {
    name.trim_start_matches(|c: char| c == '.' || c.is_whitespace())
        .trim_end_matches(|c: char| c == '.' || c.is_whitespace() || is_joiner(c))
}

/// What a character becomes in a file name; `None` drops it.
fn portable(c: char) -> Option<char> {
    match c {
        '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => Some('_'),
        _ if c.is_whitespace() => Some(' '),
        _ if c.is_control() || is_invisible(c) => None,
        _ => Some(c),
    }
}

/// Characters that take no room or reorder the text around them: "gpj.exe" can be made to read
/// "exe.jpg".
fn is_invisible(c: char) -> bool {
    matches!(
        c,
        '\u{ad}'
            | '\u{61c}'
            | '\u{180e}'
            | '\u{200b}'
            | '\u{200e}'
            | '\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}'
            | '\u{feff}'
            | '\u{fff9}'..='\u{fffb}'
            | '\u{e0000}'..='\u{e007f}'
    )
}

/// Needed inside words of several scripts and inside emoji, never at the end of a name.
fn is_joiner(c: char) -> bool {
    matches!(c, '\u{200c}' | '\u{200d}')
}

fn collapse_spaces(chars: impl Iterator<Item = char>) -> String {
    let mut result = String::new();
    for c in chars {
        if c != ' ' || !result.ends_with(' ') {
            result.push(c);
        }
    }
    result
}

/// Splits before the last dot. The second part is empty when what follows is not an extension.
fn split_extension(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(dot) if dot > 0 && is_extension(&name[dot + 1..]) => name.split_at(dot),
        _ => (name, ""),
    }
}

fn is_extension(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= MAX_EXTENSION_BYTES
        && !text.contains(|c: char| c.is_whitespace())
}

/// Like [`split_extension`], keeping double extensions together.
fn split_extensions(name: &str) -> (&str, &str) {
    let (stem, last) = split_extension(name);
    let (inner_stem, inner) = split_extension(stem);
    let known = |extension: &str| {
        INNER_EXTENSIONS.contains(&extension.trim_start_matches('.').to_lowercase().as_str())
    };
    if !last.is_empty() && known(inner) {
        name.split_at(inner_stem.len())
    } else {
        (stem, last)
    }
}

/// Splits a name already numbered, "photo (2)", into "photo" and the next number to try.
fn numbered(stem: &str) -> (&str, u64) {
    stem.strip_suffix(')')
        .and_then(|rest| rest.rsplit_once(" ("))
        .filter(|(base, digits)| {
            !base.is_empty() && digits.len() <= 4 && digits.bytes().all(|b| b.is_ascii_digit())
        })
        .and_then(|(base, digits)| Some((base, digits.parse::<u64>().ok()? + 1)))
        .unwrap_or((stem, 2))
}

fn shorten(name: &str) -> String {
    if name.len() <= MAX_BYTES {
        return name.into();
    }
    let (stem, extensions) = split_extensions(name);
    let mut end = MAX_BYTES.saturating_sub(extensions.len()).min(stem.len());
    while !stem.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}{extensions}", stem[..end].trim_end())
}

fn is_reserved(name: &str) -> bool {
    let base = name.split('.').next().unwrap_or(name).trim().to_lowercase();
    RESERVED.contains(&base.as_str())
        || RESERVED_NUMBERED.iter().any(|device| {
            base.strip_prefix(device)
                .is_some_and(|rest| rest.len() == 1 && rest.bytes().all(|b| b.is_ascii_digit()))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[track_caller]
    fn check(proposed: &str, expected: &str) {
        assert_eq!(sanitize_file_name(proposed), expected, "{proposed:?}");
    }

    #[test]
    fn an_ordinary_name_is_left_alone() {
        for name in [
            "report.pdf",
            "Été 2026 – photos.zip",
            "日本語.txt",
            "__init__.py",
            "J.K. notes.md",
            "👩\u{200d}🚀.png",
        ] {
            check(name, name);
        }
    }

    #[test]
    fn a_name_cannot_leave_the_download_folder() {
        check("../../etc/passwd", "_.._etc_passwd");
        check(r"..\..\boot.ini", "_.._boot.ini");
        check("/etc/passwd", "_etc_passwd");
        check("..", "download");
    }

    #[test]
    fn a_downloaded_file_is_never_hidden() {
        check(".bashrc", "bashrc");
        check(" . .profile", "profile");
    }

    #[test]
    fn a_name_cannot_lie_about_its_extension() {
        check("cv\u{202e}fdp.sh", "cvfdp.sh");
        check(
            "photo.png                                 .sh",
            "photo.png.sh",
        );
        check("photo.png\r\n.sh", "photo.png.sh");
        check("setup.sh\u{200d}", "setup.sh");
        check("se\u{200b}tup.s\u{ad}h", "setup.sh");
    }

    #[test]
    fn characters_refused_by_other_systems_are_replaced() {
        check("12:30 <draft>?.txt", "12_30 _draft__.txt");
        check("trailing. . ", "trailing");
    }

    #[test]
    fn device_names_are_escaped() {
        check("CON", "_CON");
        check("nul.txt", "_nul.txt");
        check("com1.log", "_com1.log");
        check("console.log", "console.log");
        check("com10.log", "com10.log");
    }

    #[test]
    fn a_name_without_anything_usable_gets_a_neutral_one() {
        for proposed in ["", "   ", "...", "\u{202e}\0"] {
            check(proposed, "download");
        }
    }

    #[test]
    fn a_long_name_is_cut_before_its_extensions() {
        let long = "é".repeat(300);
        let name = sanitize_file_name(&format!("{long}.pdf.sh"));
        assert!(name.len() <= MAX_BYTES);
        assert!(name.ends_with("é.pdf.sh"));
    }

    #[test]
    fn a_free_name_is_kept() {
        assert_eq!(unique_file_name("a.pdf", ["b.pdf"]), "a.pdf");
    }

    #[test]
    fn a_taken_name_gets_a_number_before_its_extension() {
        let unique = |name: &str, existing: &[&str]| unique_file_name(name, existing);
        assert_eq!(unique("file.pdf", &["file.pdf"]), "file (2).pdf");
        assert_eq!(unique("file", &["file"]), "file (2)");
        assert_eq!(unique("a.tar.gz", &["a.tar.gz"]), "a (2).tar.gz");
        assert_eq!(unique("v1.2.zip", &["v1.2.zip"]), "v1.2 (2).zip");
        assert_eq!(
            unique("file.pdf", &["file.pdf", "file (2).pdf"]),
            "file (3).pdf"
        );
    }

    #[test]
    fn numbering_goes_on_from_the_number_already_there() {
        let existing = ["file (2).pdf"];
        assert_eq!(unique_file_name("file (2).pdf", existing), "file (3).pdf");
    }

    #[test]
    fn a_name_that_differs_only_by_case_is_taken() {
        assert_eq!(unique_file_name("File.PDF", ["file.pdf"]), "File (2).PDF");
    }

    proptest! {
        #[test]
        fn a_sanitised_name_is_always_a_single_safe_component(proposed in any::<String>()) {
            let name = sanitize_file_name(&proposed);
            prop_assert!(!name.is_empty() && name.len() <= MAX_BYTES + 1);
            prop_assert!(!name.starts_with('.') && !name.ends_with(['.', ' ']));
            prop_assert!(!name.contains(['/', '\\', ':', '\0']));
            prop_assert!(name.chars().all(|c| !c.is_control() && !is_invisible(c)));
        }

        #[test]
        fn sanitising_twice_changes_nothing(proposed in r"[a-zA-Z0-9éà ._()/:\u{202e}-]{0,300}") {
            let once = sanitize_file_name(&proposed);
            prop_assert_eq!(sanitize_file_name(&once), once);
        }

        #[test]
        fn a_unique_name_is_never_taken(
            name in "[ab]{1,2}( \\([1-3]\\))?(\\.pdf)?",
            existing in proptest::collection::vec("[abAB]{1,2}( \\([1-4]\\))?(\\.pdf)?", 0..30),
        ) {
            let unique = unique_file_name(&name, &existing).to_lowercase();
            prop_assert!(existing.iter().all(|taken| taken.to_lowercase() != unique));
        }
    }
}
