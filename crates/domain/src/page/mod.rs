//! Volatile state of a live page. Never persisted.

mod progress;
mod zoom;

pub use progress::LoadingBar;
pub use zoom::{
    DEFAULT_ZOOM, MAX_ZOOM, MIN_ZOOM, clamp_zoom, is_zoomed, zoom_in, zoom_out, zoom_percent,
};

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

impl FindState {
    /// The user typed something that is nowhere in the page.
    pub fn found_nothing(&self) -> bool {
        !self.query.is_empty() && self.total == 0
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MediaState {
    pub playing: bool,
    pub title: String,
    pub artist: String,
    pub has_video: bool,
    /// Width over height of the video, once known.
    pub aspect_ratio: Option<f32>,
}

impl MediaState {
    /// One line naming what plays, `None` when the page said nothing about it.
    pub fn label(&self) -> Option<String> {
        match (self.title.trim(), self.artist.trim()) {
            ("", "") => None,
            (title, "") => Some(title.to_owned()),
            ("", artist) => Some(artist.to_owned()),
            (title, artist) => Some(format!("{title} \u{b7} {artist}")),
        }
    }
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
            zoom: DEFAULT_ZOOM,
            security: ConnectionSecurity::default(),
            error: None,
            crashed: false,
            find: None,
            media: None,
            blocked_requests: 0,
            hovered_link: None,
        }
    }

    /// Forgets what belonged to the previous document. Zoom and mute are choices of the user
    /// about the tab, and history is reported by the engine: they stay.
    pub fn begin_navigation(&mut self, url: impl Into<String>) {
        let previous = std::mem::replace(self, Self::new(self.tab, url));
        self.loading = true;
        self.muted = previous.muted;
        self.zoom = previous.zoom;
        self.can_go_back = previous.can_go_back;
        self.can_go_forward = previous.can_go_forward;
    }

    /// Nothing was loaded yet, or nothing worth keeping.
    pub fn is_blank(&self) -> bool {
        self.url.is_empty() || self.url == "about:blank"
    }

    /// Whether the page could not be shown.
    pub fn is_broken(&self) -> bool {
        self.crashed || self.error.is_some()
    }

    /// Whether unloading the page in the background would go unnoticed.
    pub fn can_be_unloaded(&self) -> bool {
        let playing = self.media.as_ref().is_some_and(|media| media.playing);
        !self.loading && !self.audible && !playing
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

#[cfg(test)]
mod tests {
    use super::*;

    fn page() -> Page {
        Page::new(TabId(1), "https://example.com/")
    }

    #[test]
    fn a_navigation_forgets_the_previous_document() {
        let mut page = page();
        page.crashed = true;
        page.blocked_requests = 12;
        page.find = Some(FindState::default());
        page.begin_navigation("https://example.org/");
        assert_eq!(page.url, "https://example.org/");
        assert!(page.loading && !page.is_broken());
        assert_eq!((page.blocked_requests, page.find), (0, None));
    }

    #[test]
    fn a_navigation_keeps_what_the_user_chose_for_the_tab() {
        let mut page = page();
        page.zoom = 1.5;
        page.muted = true;
        page.can_go_back = true;
        page.begin_navigation("https://example.org/");
        assert!(page.muted && page.can_go_back && is_zoomed(page.zoom));
    }

    #[test]
    fn a_page_without_address_is_blank() {
        assert!(Page::new(TabId(1), "").is_blank());
        assert!(Page::new(TabId(1), "about:blank").is_blank());
        assert!(!page().is_blank());
    }

    #[test]
    fn an_idle_page_can_be_unloaded_but_not_one_that_plays() {
        assert!(page().can_be_unloaded());
        let mut audible = page();
        audible.audible = true;
        let mut silent_video = page();
        silent_video.media = Some(MediaState {
            playing: true,
            ..MediaState::default()
        });
        let mut loading = page();
        loading.loading = true;
        for busy in [audible, silent_video, loading] {
            assert!(!busy.can_be_unloaded(), "{busy:?}");
        }
    }

    #[test]
    fn a_media_label_skips_what_is_unknown() {
        let media = |title: &str, artist: &str| MediaState {
            title: title.into(),
            artist: artist.into(),
            ..MediaState::default()
        };
        assert_eq!(media("Dawn", "Ada").label().as_deref(), Some("Dawn · Ada"));
        assert_eq!(media("Dawn", " ").label().as_deref(), Some("Dawn"));
        assert_eq!(media("", "Ada").label().as_deref(), Some("Ada"));
        assert_eq!(media("", "").label(), None);
    }

    #[test]
    fn an_empty_search_is_not_a_failed_search() {
        let find = |query: &str, total| FindState {
            query: query.into(),
            current: 0,
            total,
        };
        assert!(!find("", 0).found_nothing());
        assert!(!find("sun", 3).found_nothing());
        assert!(find("sun", 0).found_nothing());
    }
}
