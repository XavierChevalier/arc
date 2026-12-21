//! Reading what other browsers leave on disk.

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
}
