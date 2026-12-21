//! Volatile state of a live page. Never persisted.

use crate::ids::TabId;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageError {
    /// Chromium network error code (negative).
    pub code: i32,
    /// Its symbolic name, e.g. `ERR_NAME_NOT_RESOLVED`.
    pub name: String,
    pub url: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FindState {
    pub query: String,
    /// 1-based position of the highlighted match, 0 when there is none.
    pub current: u32,
    pub total: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MediaState {
    pub playing: bool,
    pub title: String,
    pub artist: String,
    pub has_video: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ConnectionSecurity {
    Secure,
    #[default]
    Insecure,
    /// A page of the browser itself.
    Internal,
    /// `localhost`, private addresses and local files.
    Local,
    /// The certificate was rejected.
    Broken,
}

#[derive(Clone, Debug, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent facts reported by the engine"
)]
pub struct Page {
    pub tab: TabId,
    pub url: String,
    pub loading: bool,
    /// 0 to 1 while loading.
    pub progress: f32,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub audible: bool,
    pub muted: bool,
    /// 1 is 100 %.
    pub zoom: f64,
    pub security: ConnectionSecurity,
    pub error: Option<PageError>,
    pub crashed: bool,
    pub find: Option<FindState>,
    pub media: Option<MediaState>,
    pub blocked_requests: u32,
    pub hovered_link: Option<String>,
}

impl Page {
    pub fn new(tab: TabId, url: impl Into<String>) -> Self {
        Self {
            tab,
            url: url.into(),
            loading: false,
            progress: 0.0,
            can_go_back: false,
            can_go_forward: false,
            audible: false,
            muted: false,
            zoom: 1.0,
            security: ConnectionSecurity::default(),
            error: None,
            crashed: false,
            find: None,
            media: None,
            blocked_requests: 0,
            hovered_link: None,
        }
    }
}

/// Where a link or an address should open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Disposition {
    Current,
    #[default]
    NewTab,
    BackgroundTab,
    Preview,
    MiniWindow,
    NewWindow,
    Split,
}
