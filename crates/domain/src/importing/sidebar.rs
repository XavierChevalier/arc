//! The sidebar file of a spaces-based browser.
//!
//! Its lists alternate identifiers and objects, and the tree is spread over a flat list of items
//! that refer to each other. A reference may be missing, repeated or circular.

use super::node::{Budget, MAX_DEPTH, folder, link};
use super::{ImportedData, ImportedNode, ImportedSpace};
use crate::markup::one_line;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Longest emoji sequence worth keeping: families and flags are several characters.
const MAX_ICON_CHARS: usize = 12;

pub(super) fn parse(json: &str) -> Option<ImportedData> {
    let document: Value = serde_json::from_str(json).ok()?;
    let containers = document.get("sidebar")?.get("containers")?.as_array()?;
    let mut data = ImportedData::default();
    for container in containers {
        let mut items = Items::of(container);
        for space in objects(container, "spaces") {
            data.spaces.push(ImportedSpace {
                name: one_line(text(space, "title")),
                icon: icon(space),
                pinned: pinned_list(space)
                    .map(|id| items.content(id))
                    .unwrap_or_default(),
            });
        }
        // The tiles shared by all spaces. There is one list per profile, each with its own id.
        for id in list(container, "topAppsContainerIDs").filter_map(Value::as_str) {
            data.bookmarks.extend(items.content(id));
        }
    }
    Some(data)
}

/// The flat list of items, by identifier.
struct Items<'a> {
    by_id: BTreeMap<&'a str, &'a Value>,
    /// For lists that are not described themselves but that items claim as their parent.
    by_parent: BTreeMap<&'a str, Vec<&'a str>>,
    /// An item shows once, which also puts an end to circular references.
    visited: BTreeSet<&'a str>,
    budget: Budget,
}

impl<'a> Items<'a> {
    fn of(container: &'a Value) -> Self {
        let mut by_id = BTreeMap::new();
        let mut by_parent: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for item in objects(container, "items") {
            let id = text(item, "id");
            by_id.insert(id, item);
            by_parent
                .entry(text(item, "parentID"))
                .or_default()
                .push(id);
        }
        Self {
            by_id,
            by_parent,
            visited: BTreeSet::new(),
            budget: Budget::new(),
        }
    }

    fn content(&mut self, list: &str) -> Vec<ImportedNode> {
        let mut nodes = Vec::new();
        self.collect(list, 0, &mut nodes);
        nodes
    }

    /// Adds what the item `parent` contains to `nodes`.
    fn collect(&mut self, parent: &str, depth: usize, nodes: &mut Vec<ImportedNode>) {
        if depth > MAX_DEPTH {
            return;
        }
        for id in self.children(parent) {
            let Some(item) = self.by_id.get(id).copied() else {
                continue;
            };
            if !self.visited.insert(id) || !self.budget.spend() {
                continue;
            }
            let data = item.get("data");
            if let Some(tab) = data.and_then(|data| data.get("tab")) {
                nodes.extend(tab_link(item, tab));
            } else if data.is_some_and(|data| data.get("list").is_some()) {
                let mut children = Vec::new();
                self.collect(id, depth + 1, &mut children);
                nodes.push(folder(text(item, "title"), children));
            } else {
                // Split views, and whatever comes next: the tabs in there still count.
                self.collect(id, depth + 1, nodes);
            }
        }
    }

    fn children(&self, parent: &str) -> Vec<&'a str> {
        let described = self
            .by_id
            .get(parent)
            .and_then(|item| item.get("childrenIds"))
            .and_then(Value::as_array);
        match described {
            Some(ids) => ids.iter().filter_map(Value::as_str).collect(),
            None => self.by_parent.get(parent).cloned().unwrap_or_default(),
        }
    }
}

fn tab_link(item: &Value, tab: &Value) -> Option<ImportedNode> {
    // The title of the item is the name the user gave; the saved one comes from the page.
    let title = [text(item, "title"), text(tab, "savedTitle")]
        .into_iter()
        .find(|title| !title.trim().is_empty())
        .unwrap_or_default();
    link(title, text(tab, "savedURL"))
}

/// The identifier that follows the "pinned" marker. Later versions wrap markers in objects.
fn pinned_list(space: &Value) -> Option<&str> {
    ["containerIDs", "newContainerIDs"]
        .into_iter()
        .find_map(|field| {
            let entries = space.get(field)?.as_array()?;
            entries.windows(2).find_map(|pair| {
                let is_marker = pair[0] == "pinned" || pair[0].get("pinned").is_some();
                is_marker.then(|| pair[1].as_str()).flatten()
            })
        })
}

fn icon(space: &Value) -> Option<String> {
    let emoji = space.get("customInfo")?.get("iconType")?.get("emoji_v2")?;
    let emoji = emoji.as_str()?.trim();
    (!emoji.is_empty() && emoji.chars().count() <= MAX_ICON_CHARS).then(|| emoji.to_owned())
}

fn list<'a>(value: &'a Value, field: &str) -> impl Iterator<Item = &'a Value> {
    let list = value.get(field).and_then(Value::as_array);
    list.into_iter().flatten()
}

/// The objects of a list that alternates them with their identifiers.
fn objects<'a>(value: &'a Value, field: &str) -> impl Iterator<Item = &'a Value> {
    list(value, field).filter(|entry| entry.is_object())
}

fn text<'a>(value: &'a Value, field: &str) -> &'a str {
    value.get(field).and_then(Value::as_str).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn an_icon_is_a_single_emoji() {
        let read = |emoji| icon(&json!({"customInfo": {"iconType": {"emoji_v2": emoji}}}));
        assert_eq!(read(" 🌻 "), Some("🌻".into()));
        assert_eq!(read(" "), None);
        assert_eq!(read(&"sunflower ".repeat(9)), None);
    }
}
