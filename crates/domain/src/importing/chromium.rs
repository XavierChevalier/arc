//! The `Bookmarks` file of Chromium browsers: `{"roots": {"bookmark_bar": {…}, "other": {…}}}`.

use super::node::{Budget, MAX_DEPTH, folder, link};
use super::{ImportedData, ImportedNode};
use serde_json::Value;

const BAR: &str = "bookmark_bar";

pub(super) fn parse(json: &str) -> Option<ImportedData> {
    let document: Value = serde_json::from_str(json).ok()?;
    let roots = document.get("roots")?.as_object()?;
    let mut budget = Budget::new();
    // The bar is what the user sees all day: its content comes first, without a folder around.
    let mut bookmarks = roots
        .get(BAR)
        .map(|bar| children(bar, 0, &mut budget))
        .unwrap_or_default();
    for (_, root) in roots.iter().filter(|(key, _)| *key != BAR) {
        let content = children(root, 1, &mut budget);
        if !content.is_empty() {
            bookmarks.push(folder(text(root, "name"), content));
        }
    }
    Some(ImportedData {
        bookmarks,
        ..ImportedData::default()
    })
}

fn children(parent: &Value, depth: usize, budget: &mut Budget) -> Vec<ImportedNode> {
    let nodes = parent.get("children").and_then(Value::as_array);
    nodes
        .into_iter()
        .flatten()
        .filter_map(|node| read(node, depth, budget))
        .collect()
}

fn read(node: &Value, depth: usize, budget: &mut Budget) -> Option<ImportedNode> {
    if !budget.spend() {
        return None;
    }
    match text(node, "type") {
        "url" => link(text(node, "name"), text(node, "url")),
        "folder" if depth < MAX_DEPTH => {
            let content = children(node, depth + 1, budget);
            Some(folder(text(node, "name"), content))
        }
        _ => None,
    }
}

fn text<'a>(value: &'a Value, field: &str) -> &'a str {
    value.get(field).and_then(Value::as_str).unwrap_or_default()
}
