use std::fs;
use std::path::Path;

/// The names of what a directory holds, hidden files included. Answers
/// `FileRequest::ListDirectory`: a directory that does not exist yet, or that cannot be read, has
/// nothing to replace as far as we know.
pub fn names_in(directory: &Path) -> Vec<String> {
    let entries = fs::read_dir(directory).into_iter().flatten().flatten();
    entries
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_and_directories_are_named() {
        let place = tempfile::tempdir().unwrap();
        fs::write(place.path().join("report.pdf"), "").unwrap();
        fs::create_dir(place.path().join("photos")).unwrap();
        let mut names = names_in(place.path());
        names.sort();
        assert_eq!(names, ["photos", "report.pdf"]);
    }

    #[test]
    fn a_directory_that_does_not_exist_holds_nothing() {
        let place = tempfile::tempdir().unwrap();
        assert!(names_in(&place.path().join("missing")).is_empty());
    }
}
