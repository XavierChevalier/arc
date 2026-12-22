use cef::FileDialogMode;
use solstice_application::ports::engine::FileChoice;

pub(crate) fn choice(mode: FileDialogMode, suggested: &str) -> FileChoice {
    match mode {
        FileDialogMode::OPEN_MULTIPLE => FileChoice::Several,
        FileDialogMode::OPEN_FOLDER => FileChoice::Folder,
        FileDialogMode::SAVE => FileChoice::Save {
            file_name: file_name(suggested),
        },
        _ => FileChoice::One,
    }
}

/// Chromium groups extensions as `.png;.jpg`, one group per accepted type.
pub(crate) fn extensions(groups: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut extensions: Vec<String> = Vec::new();
    for group in groups {
        for extension in group.split(';').map(str::trim) {
            let valid = extension.len() > 1 && extension.starts_with('.');
            if valid && !extensions.iter().any(|known| known == extension) {
                extensions.push(extension.to_owned());
            }
        }
    }
    extensions
}

/// Extensions a form field accepts. None means that anything goes, which is also the answer for a
/// type nobody knows: better too many files to choose from than none.
pub(crate) fn accepted(accept: &str, of_type: impl Fn(&str) -> Vec<String>) -> Vec<String> {
    let mut groups = Vec::new();
    for entry in accept.split(',').map(|entry| entry.trim().to_lowercase()) {
        if entry.starts_with('.') {
            groups.push(entry);
        } else if entry.contains('/') {
            let known = of_type(&entry);
            if known.is_empty() {
                return Vec::new();
            }
            groups.extend(known.iter().map(|extension| format!(".{extension}")));
        }
    }
    extensions(groups)
}

/// Keeps the last component of what a site suggests, and never a name that means a directory.
pub(crate) fn file_name(suggested: &str) -> String {
    let last = suggested.rsplit(['/', '\\']).next().unwrap_or_default();
    let name = super::text::clean(last, 200);
    if name.is_empty() || name.chars().all(|character| character == '.') {
        "download".to_owned()
    } else {
        name
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn accepted_types_are_listed_once() {
        let groups = [
            ".png;.jpg".to_owned(),
            ".jpg; .gif".to_owned(),
            String::new(),
        ];
        assert_eq!(extensions(groups), [".png", ".jpg", ".gif"]);
    }

    #[test]
    fn a_field_accepts_extensions_and_types() {
        let of_type = |mime: &str| match mime {
            "image/*" => vec!["png".to_owned(), "jpg".to_owned()],
            _ => Vec::new(),
        };
        assert_eq!(
            accepted(" .TXT, image/*,.png", of_type),
            [".txt", ".png", ".jpg"]
        );
        assert!(accepted("", of_type).is_empty());
        assert!(accepted(".txt,model/unheard-of", of_type).is_empty());
    }

    #[test]
    fn a_suggested_path_is_reduced_to_a_name() {
        assert_eq!(file_name("../../etc/passwd"), "passwd");
        assert_eq!(file_name("C:\\Windows\\notes.txt"), "notes.txt");
        assert_eq!(file_name(".."), "download");
        assert_eq!(file_name(""), "download");
    }

    #[test]
    fn saving_carries_the_suggested_name() {
        assert_eq!(
            choice(FileDialogMode::SAVE, "/tmp/report.pdf"),
            FileChoice::Save {
                file_name: "report.pdf".into()
            }
        );
    }

    proptest! {
        #[test]
        fn a_file_name_never_leaves_its_directory(suggested in ".*") {
            let name = file_name(&suggested);
            prop_assert!(!name.is_empty() && !name.contains(['/', '\\']));
            prop_assert!(name != "." && name != "..");
        }
    }
}
