//! Reading what other browsers leave on disk, and writing what they can read.
//!
//! These files belong to programs that change without notice. What is not understood is skipped;
//! only a file of another kind altogether is an error.

mod chromium;
mod netscape;
mod node;
mod rows;
mod sidebar;
#[cfg(test)]
mod tests;

pub use netscape::export_bookmarks_html;
pub use rows::{BookmarkRow, Epoch, MAX_IMPORTED_VISITS, imported_bookmarks, imported_visit};

use crate::time::Timestamp;

/// Data in the shape the workspace can absorb, whatever browser it came from.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ImportedData {
    pub spaces: Vec<ImportedSpace>,
    pub bookmarks: Vec<ImportedNode>,
    pub history: Vec<ImportedVisit>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImportedSpace {
    /// Empty when the space had no name.
    pub name: String,
    pub icon: Option<String>,
    pub pinned: Vec<ImportedNode>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ImportedNode {
    Link {
        title: String,
        url: String,
    },
    Folder {
        /// Empty when the folder had no name.
        name: String,
        children: Vec<ImportedNode>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImportedVisit {
    pub url: String,
    pub title: String,
    pub visited_at: Timestamp,
    pub visit_count: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ImportFormat {
    /// The `Bookmarks` JSON file of Chromium browsers.
    ChromiumBookmarks,
    /// The Netscape bookmark HTML every browser can export.
    BookmarksHtml,
    /// The sidebar JSON file of a spaces-based browser.
    SidebarJson,
    /// The `History` database of Chromium browsers.
    ChromiumHistory,
    /// The `places.sqlite` database of Firefox browsers: history and bookmarks.
    FirefoxPlaces,
}

impl ImportFormat {
    /// Whether the file is a database, which is read row by row rather than as a text.
    pub const fn is_database(self) -> bool {
        matches!(self, Self::ChromiumHistory | Self::FirefoxPlaces)
    }
}

/// Files over this size are refused without being read.
pub const MAX_IMPORT_BYTES: usize = 64 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ImportError {
    #[error("the file is too large")]
    TooLarge,
    #[error("the file is not of the expected kind")]
    NotRecognised,
}

/// Reads a file whose kind is known.
pub fn parse_import(format: ImportFormat, content: &str) -> Result<ImportedData, ImportError> {
    if content.len() > MAX_IMPORT_BYTES {
        return Err(ImportError::TooLarge);
    }
    let content = content.trim_start_matches('\u{feff}');
    match format {
        ImportFormat::ChromiumBookmarks => chromium::parse(content),
        ImportFormat::BookmarksHtml => netscape::parse(content),
        ImportFormat::SidebarJson => sidebar::parse(content),
        ImportFormat::ChromiumHistory | ImportFormat::FirefoxPlaces => None,
    }
    .ok_or(ImportError::NotRecognised)
}

/// Reads a file chosen by the user, who should not have to know its kind.
pub fn parse_any_import(content: &str) -> Result<(ImportFormat, ImportedData), ImportError> {
    for format in [
        ImportFormat::BookmarksHtml,
        ImportFormat::ChromiumBookmarks,
        ImportFormat::SidebarJson,
    ] {
        match parse_import(format, content) {
            Ok(data) => return Ok((format, data)),
            Err(ImportError::NotRecognised) => {}
            Err(error) => return Err(error),
        }
    }
    Err(ImportError::NotRecognised)
}
