//! What the databases of other browsers say, row by row. Reading the rows is the work of the
//! storage; understanding them is done here.

use super::node::{Budget, MAX_DEPTH, folder, link};
use super::{ImportedNode, ImportedVisit};
use crate::markup::one_line;
use crate::time::Timestamp;
use std::collections::BTreeMap;
use url::Url;

/// Pages of a history worth bringing. The oldest stay behind: nobody looks for them, and each one
/// makes every search a little longer.
pub const MAX_IMPORTED_VISITS: usize = 20_000;

/// Longer addresses carry data rather than a place to go back to.
const LONGEST_ADDRESS: usize = 4_096;

/// Where a browser starts counting the microseconds of its dates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Epoch {
    /// January 1st, 1601, as Chromium does.
    Year1601,
    /// January 1st, 1970, as Firefox does.
    Year1970,
}

impl Epoch {
    fn date(self, microseconds: i64) -> Option<Timestamp> {
        const FROM_1601_TO_1970: i64 = 11_644_473_600_000;
        let start = match self {
            Self::Year1601 => FROM_1601_TO_1970,
            Self::Year1970 => 0,
        };
        let date = (microseconds / 1_000).checked_sub(start)?;
        (date > 0).then_some(Timestamp(date))
    }
}

/// A page someone went to. `None` for what is not a place of the web, or has no date.
pub fn imported_visit(
    url: &str,
    title: &str,
    last_visit: i64,
    epoch: Epoch,
    count: i64,
) -> Option<ImportedVisit> {
    if url.len() > LONGEST_ADDRESS {
        return None;
    }
    let url = Url::parse(url).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    Some(ImportedVisit {
        url: url.into(),
        title: one_line(title),
        visited_at: epoch.date(last_visit)?,
        visit_count: u32::try_from(count.max(1)).unwrap_or(u32::MAX),
    })
}

/// A bookmark, a folder or a separator of a table where each names its parent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BookmarkRow {
    pub id: i64,
    pub parent: i64,
    pub title: String,
    /// `None` for a folder.
    pub url: Option<String>,
}

/// The content of the folders `roots`, one after the other. The rows of a folder come in the order
/// the user gave them.
pub fn imported_bookmarks(rows: Vec<BookmarkRow>, roots: &[i64]) -> Vec<ImportedNode> {
    let mut children: BTreeMap<i64, Vec<BookmarkRow>> = BTreeMap::new();
    for row in rows {
        children.entry(row.parent).or_default().push(row);
    }
    let mut tree = Tree {
        children,
        budget: Budget::new(),
    };
    roots
        .iter()
        .flat_map(|root| tree.content(*root, 0))
        .collect()
}

struct Tree {
    children: BTreeMap<i64, Vec<BookmarkRow>>,
    budget: Budget,
}

impl Tree {
    /// Taken out as they are read: a damaged table where a folder is inside itself has an end.
    fn content(&mut self, parent: i64, depth: usize) -> Vec<ImportedNode> {
        let rows = self.children.remove(&parent).unwrap_or_default();
        rows.iter()
            .filter_map(|row| self.node(row, depth))
            .collect()
    }

    fn node(&mut self, row: &BookmarkRow, depth: usize) -> Option<ImportedNode> {
        if !self.budget.spend() {
            return None;
        }
        if let Some(url) = &row.url {
            return link(&row.title, url);
        }
        if depth >= MAX_DEPTH {
            return None;
        }
        let content = self.content(row.id, depth + 1);
        // Separators and saved searches would become empty folders.
        (!content.is_empty()).then(|| folder(&row.title, content))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn at(url: &str, last_visit: i64, epoch: Epoch) -> Option<ImportedVisit> {
        imported_visit(url, " News\nof the day ", last_visit, epoch, 3)
    }

    #[test]
    fn dates_of_every_browser_become_the_same() {
        // 2025-10-09T08:53:20Z.
        let expected = ImportedVisit {
            url: "https://news.example/".into(),
            title: "News of the day".into(),
            visited_at: Timestamp(1_760_000_000_000),
            visit_count: 3,
        };
        let url = "https://news.example";
        let chromium = at(url, 13_404_473_600_000_000, Epoch::Year1601);
        assert_eq!(chromium.as_ref(), Some(&expected));
        let firefox = at(url, 1_760_000_000_000_000, Epoch::Year1970);
        assert_eq!(firefox, Some(expected));
    }

    #[test]
    fn only_dated_pages_of_the_web_are_brought() {
        let date = 1_760_000_000_000_000;
        for url in ["chrome://settings/", "file:///home/ada/a.html", "", "?"] {
            assert_eq!(at(url, date, Epoch::Year1970), None, "{url}");
        }
        let long = format!("https://news.example/{}", "a".repeat(LONGEST_ADDRESS));
        assert_eq!(at(&long, date, Epoch::Year1970), None);
        // Chromium writes 0 for a page that was only typed or bookmarked.
        assert_eq!(at("https://news.example/", 0, Epoch::Year1601), None);
    }

    fn row(id: i64, parent: i64, title: &str, url: Option<&str>) -> BookmarkRow {
        BookmarkRow {
            id,
            parent,
            title: title.into(),
            url: url.map(Into::into),
        }
    }

    #[test]
    fn folders_find_their_content_wherever_it_is_in_the_table() {
        let rows = vec![
            row(12, 11, "Rye", Some("https://rye.example/")),
            row(10, 2, "Search", Some("place:sort=8")),
            row(11, 3, "Bread", None),
            row(13, 2, "", None),
            row(14, 2, "Oven", Some("https://oven.example/")),
            row(15, 4, "Not asked for", Some("https://tag.example/")),
        ];
        let link = |title: &str, url: &str| ImportedNode::Link {
            title: title.into(),
            url: url.into(),
        };
        let bread = ImportedNode::Folder {
            name: "Bread".into(),
            children: vec![link("Rye", "https://rye.example/")],
        };
        let oven = link("Oven", "https://oven.example/");
        assert_eq!(imported_bookmarks(rows, &[3, 2]), [bread, oven]);
    }

    proptest! {
        #[test]
        fn any_table_is_read_to_the_end(
            rows in prop::collection::vec((0..9_i64, 0..9_i64, any::<bool>()), 0..60),
            count: i64,
            date: i64,
        ) {
            let rows: Vec<_> = rows
                .into_iter()
                .map(|(id, parent, is_link)| row(id, parent, "x", is_link.then_some("https://a.example/")))
                .collect();
            let links = rows.iter().filter(|row| row.url.is_some()).count();
            let mut waiting = imported_bookmarks(rows, &[0, 1, 0]);
            let mut found = 0;
            while let Some(node) = waiting.pop() {
                match node {
                    ImportedNode::Link { .. } => found += 1,
                    ImportedNode::Folder { children, .. } => waiting.extend(children),
                }
            }
            prop_assert!(found <= links);
            for epoch in [Epoch::Year1601, Epoch::Year1970] {
                let _ = imported_visit("https://a.example/", "", date, epoch, count);
            }
        }
    }
}
