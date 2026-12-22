//! Titles, and finding tabs by them.

use super::{ArchivedTab, Tab, Workspace};
use crate::ids::{ItemId, TabId};
use std::borrow::Cow;

/// Between the titles of the tabs of a split that has no name of its own.
const SPLIT_SEPARATOR: &str = " · ";

impl Workspace {
    /// The name shown for an item, or `None` if it is not in the sidebar.
    pub fn display_title(&self, item: impl Into<ItemId>) -> Option<Cow<'_, str>> {
        match item.into() {
            ItemId::Tab(id) => Some(self.tab(id)?.display_title().into()),
            ItemId::Folder(id) => Some(self.folder(id)?.name.as_str().into()),
            ItemId::Split(id) => {
                let split = self.split(id)?;
                Some(split.custom_title.as_deref().map_or_else(
                    || {
                        let panes = split.panes.iter().filter_map(|pane| self.tab(*pane));
                        let titles: Vec<&str> = panes.map(Tab::display_title).collect();
                        titles.join(SPLIT_SEPARATOR).into()
                    },
                    Cow::from,
                ))
            }
        }
    }

    /// Tabs of the sidebar whose name, title or address contain every word of `text`, whatever the
    /// case, most recently used first. A blank text finds them all.
    pub fn search(&self, text: &str) -> Vec<TabId> {
        let words = words_of(text);
        let mut found: Vec<&Tab> = self.tabs().filter(|tab| mentions(tab, &words)).collect();
        found.sort_by_key(|tab| (std::cmp::Reverse(tab.last_active_at), tab.id));
        found.into_iter().map(|tab| tab.id).collect()
    }

    /// Like [`Self::search`], in the archive.
    pub fn search_archive(&self, text: &str) -> impl Iterator<Item = &ArchivedTab> {
        let words = words_of(text);
        self.archive
            .iter()
            .filter(move |entry| mentions(&entry.tab, &words))
    }
}

fn words_of(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split_whitespace()
        .map(Into::into)
        .collect()
}

fn mentions(tab: &Tab, words: &[String]) -> bool {
    let name = tab.custom_title.as_deref().unwrap_or_default();
    let haystack = [name, &tab.title, &tab.url].join("\n").to_lowercase();
    words.iter().all(|word| haystack.contains(word))
}
