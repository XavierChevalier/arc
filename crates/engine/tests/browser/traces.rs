//! What is left on the disk once Chromium stopped.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

/// Visited, then cleared with everything else.
pub(crate) const FORGOTTEN_SITE: &str = "forgotten.test";
/// The same, while its page was closing.
pub(crate) const LEAVING_SITE: &str = "leaving.test";

/// Nothing may name them once the engine stopped.
pub(crate) const CLEARED_SITES: [&str; 2] = [FORGOTTEN_SITE, LEAVING_SITE];

/// The files below `directory` that name a site, whatever the way they write letters. Chromium may
/// be at work there: what leaves meanwhile is left out.
pub(crate) fn files_that_name(site: &str, directory: &Path) -> io::Result<Vec<PathBuf>> {
    let wide: Vec<u8> = site.bytes().flat_map(|letter| [letter, 0]).collect();
    let mut found = Vec::new();
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        let Some(kind) = still_there(entry.file_type())? else {
            continue;
        };
        if kind.is_dir() {
            found.extend(still_there(files_that_name(site, &path))?.unwrap_or_default());
        } else if kind.is_file() {
            let Some(content) = still_there(fs::read(&path))? else {
                continue;
            };
            let holds = |text: &[u8]| content.windows(text.len()).any(|part| part == text);
            if path.to_string_lossy().contains(site) || holds(site.as_bytes()) || holds(&wide) {
                found.push(path);
            }
        }
    }
    Ok(found)
}

fn still_there<T>(found: io::Result<T>) -> io::Result<Option<T>> {
    match found {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        found => found.map(Some),
    }
}
