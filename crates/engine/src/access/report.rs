//! What Chromium says about the content of a page, as CEF writes it.

use serde::Deserialize;
use serde_json::{Map, Value};

/// Something changed in the document of a frame.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(super) struct Report {
    /// Identifies the document.
    pub(super) ax_tree_id: String,
    pub(super) updates: Vec<Update>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(super) struct Update {
    pub(super) tree_data: Option<Document>,
    /// Loses its children before `nodes` are read.
    pub(super) node_id_to_clear: i64,
    pub(super) root_id: i64,
    pub(super) nodes: Vec<Description>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(super) struct Document {
    /// The document around this one.
    #[serde(rename = "parent_tree_id")]
    pub(super) parent: String,
    #[serde(rename = "focus_id")]
    pub(super) focus: i64,
    /// The document that has the focus of the whole page.
    #[serde(rename = "focused_tree_id")]
    pub(super) focused: String,
}

/// A node, with everything there is to know about it.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(super) struct Description {
    pub(super) id: i64,
    pub(super) role: String,
    pub(super) state: Vec<String>,
    pub(super) location: Area,
    pub(super) offset_container_id: Option<i64>,
    pub(super) transform: Option<String>,
    pub(super) child_ids: Vec<i64>,
    pub(super) attributes: Attributes,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub(super) struct Area {
    pub(super) x: f64,
    pub(super) y: f64,
    pub(super) width: f64,
    pub(super) height: f64,
}

/// A node that only changed place.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(super) struct Move {
    pub(super) ax_tree_id: String,
    pub(super) id: i64,
    pub(super) new_location: Location,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(super) struct Location {
    pub(super) bounds: Area,
    pub(super) offset_container_id: Option<i64>,
    pub(super) transform: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(transparent)]
pub(super) struct Attributes(Map<String, Value>);

impl Attributes {
    pub(super) fn text(&self, name: &str) -> Option<&str> {
        self.0.get(name)?.as_str().filter(|text| !text.is_empty())
    }

    pub(super) fn number(&self, name: &str) -> Option<f64> {
        self.0.get(name)?.as_f64()
    }

    pub(super) fn count(&self, name: &str) -> Option<usize> {
        usize::try_from(self.0.get(name)?.as_i64()?).ok()
    }

    pub(super) fn is_set(&self, name: &str) -> bool {
        self.0.get(name).and_then(Value::as_bool) == Some(true)
    }

    pub(super) fn flag(&self, name: &str) -> Option<bool> {
        self.0.get(name)?.as_bool()
    }
}

impl Description {
    pub(super) fn is(&self, state: &str) -> bool {
        self.state.iter().any(|known| known == state)
    }
}
