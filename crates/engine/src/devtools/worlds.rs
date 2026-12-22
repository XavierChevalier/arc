//! Which script contexts exist in a page, and which one is ours.

use serde::Deserialize;

/// A connection to the page itself, or to one of the frames Chromium runs in another process.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum Session {
    #[default]
    Page,
    Frame(String),
}

/// Description of a script context, as announced by the `DevTools` protocol.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Announcement {
    id: i64,
    #[serde(default)]
    unique_id: String,
    #[serde(default)]
    origin: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    aux_data: Auxiliary,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Auxiliary {
    is_default: bool,
    r#type: String,
    frame_id: String,
}

/// A document in which our script runs apart from the page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Document {
    pub(crate) session: Session,
    /// The frame that shows it, which may show others later.
    pub(crate) frame: String,
    pub(super) id: i64,
    /// Never reused, unlike `id`: a command meant for this document cannot reach the next one.
    pub(crate) unique_id: String,
    pub(crate) origin: String,
    /// Names what it keeps on this machine. Its origin, unless another site shows it.
    storage_key: String,
}

#[derive(Debug, Default)]
pub(crate) struct Worlds {
    trusted: Trusted,
    documents: Vec<Document>,
}

/// Which script contexts are listened to.
#[derive(Debug, Default)]
enum Trusted {
    #[default]
    None,
    /// The isolated world with this name.
    World(String),
    /// Pages of this origin, themselves.
    Origin(String),
}

impl Worlds {
    /// `name` is the name given to our isolated world.
    pub(crate) fn new(name: impl Into<String>) -> Self {
        Self {
            trusted: Trusted::World(name.into()),
            documents: Vec::new(),
        }
    }

    /// Trusts the pages of an origin. Only good for pages that come with Chromium.
    pub(crate) fn of_origin(origin: impl Into<String>) -> Self {
        Self {
            trusted: Trusted::Origin(origin.into()),
            documents: Vec::new(),
        }
    }

    fn trusts(&self, new: &Announcement) -> bool {
        let isolated = !new.aux_data.is_default && new.aux_data.r#type == "isolated";
        match &self.trusted {
            Trusted::None => false,
            Trusted::World(name) => isolated && !name.is_empty() && new.name == *name,
            Trusted::Origin(origin) => new.aux_data.is_default && new.origin == *origin,
        }
    }

    /// Records the context if it is one of those we trust.
    pub(crate) fn created(&mut self, session: &Session, new: Announcement) -> Option<&Document> {
        if !self.trusts(&new) {
            return None;
        }
        self.destroyed(session, new.id);
        self.documents.push(Document {
            session: session.clone(),
            frame: new.aux_data.frame_id,
            id: new.id,
            unique_id: new.unique_id,
            storage_key: new.origin.clone(),
            origin: new.origin,
        });
        self.documents.last()
    }

    pub(crate) fn destroyed(&mut self, session: &Session, id: i64) {
        self.documents
            .retain(|document| document.session != *session || document.id != id);
    }

    pub(crate) fn cleared(&mut self, session: &Session) {
        self.documents
            .retain(|document| document.session != *session);
    }

    pub(super) fn stores_under(&mut self, unique_id: &str, key: &str) {
        for document in &mut self.documents {
            if document.unique_id == unique_id {
                key.clone_into(&mut document.storage_key);
            }
        }
    }

    pub(super) fn storage_keys(&self) -> Vec<String> {
        let keys = self.documents.iter().map(|it| it.storage_key.clone());
        keys.collect()
    }

    /// The document that sent a message, if it was sent from our world.
    pub(crate) fn sender(&self, session: &Session, id: i64) -> Option<&Document> {
        self.documents
            .iter()
            .find(|document| document.session == *session && document.id == id)
    }

    /// Documents of `origin` in the process of the page: the page itself and its own frames.
    pub(crate) fn of_page(&self, origin: &str) -> impl Iterator<Item = &Document> {
        self.documents
            .iter()
            .filter(move |document| document.session == Session::Page && document.origin == origin)
    }

    pub(crate) fn all(&self) -> impl DoubleEndedIterator<Item = &Document> {
        self.documents.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn announcement(id: i64, name: &str, kind: &str) -> Announcement {
        serde_json::from_value(json!({
            "id": id,
            "uniqueId": format!("u{id}"),
            "origin": "https://a.example",
            "name": name,
            "auxData": { "isDefault": kind == "default", "type": kind, "frameId": "F" },
        }))
        .unwrap()
    }

    #[test]
    fn a_message_from_our_world_is_attributed_to_its_document() {
        let mut worlds = Worlds::new("ours");
        worlds.created(&Session::Page, announcement(3, "ours", "isolated"));
        let sender = worlds.sender(&Session::Page, 3).unwrap();
        assert_eq!(sender.origin, "https://a.example");
    }

    #[test]
    fn a_message_from_the_page_or_from_another_world_has_no_sender() {
        let mut worlds = Worlds::new("ours");
        worlds.created(&Session::Page, announcement(1, "", "default"));
        worlds.created(&Session::Page, announcement(2, "tweaks", "isolated"));
        worlds.created(&Session::Page, announcement(3, "ours", "default"));
        for id in 0..5 {
            assert_eq!(worlds.sender(&Session::Page, id), None);
        }
    }

    #[test]
    fn the_same_number_in_another_process_is_another_document() {
        let mut worlds = Worlds::new("ours");
        let frame = Session::Frame("S1".into());
        worlds.created(&Session::Page, announcement(3, "ours", "isolated"));
        assert_eq!(worlds.sender(&frame, 3), None);
        worlds.created(&frame, announcement(3, "ours", "isolated"));
        worlds.cleared(&Session::Page);
        assert!(worlds.sender(&frame, 3).is_some());
        assert_eq!(worlds.sender(&Session::Page, 3), None);
    }

    #[test]
    fn a_document_that_went_away_cannot_speak() {
        let mut worlds = Worlds::new("ours");
        worlds.created(&Session::Page, announcement(3, "ours", "isolated"));
        worlds.destroyed(&Session::Page, 3);
        assert_eq!(worlds.sender(&Session::Page, 3), None);
    }

    #[test]
    fn frames_of_other_sites_are_not_part_of_the_page() {
        let mut worlds = Worlds::new("ours");
        worlds.created(&Session::Page, announcement(3, "ours", "isolated"));
        worlds.created(
            &Session::Frame("S".into()),
            announcement(4, "ours", "isolated"),
        );
        assert_eq!(worlds.of_page("https://a.example").count(), 1);
        assert_eq!(worlds.of_page("https://b.example").count(), 0);
    }

    #[test]
    fn an_origin_is_trusted_in_its_own_world_only() {
        let mut worlds = Worlds::of_origin("https://a.example");
        assert!(
            worlds
                .created(&Session::Page, announcement(1, "", "default"))
                .is_some()
        );
        assert!(
            worlds
                .created(&Session::Page, announcement(2, "x", "isolated"))
                .is_none()
        );
        let mut others = Worlds::of_origin("https://b.example");
        assert!(
            others
                .created(&Session::Page, announcement(1, "", "default"))
                .is_none()
        );
    }

    #[test]
    fn a_world_without_a_name_is_never_ours() {
        let mut worlds = Worlds::new("");
        assert!(
            worlds
                .created(&Session::Page, announcement(1, "", "isolated"))
                .is_none()
        );
    }
}
