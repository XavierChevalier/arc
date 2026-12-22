//! The web engine: a set of live pages, each rendered to a picture.

mod event;
mod input;
mod request;
mod secret;

pub use event::{
    CertificateSummary, ContextTarget, DialogKind, EngineEvent, FileChoice, TransferState,
};
pub use input::{Button, Buttons, Cursor, KeyInput, Modifiers, PageInput};
pub use request::{CaptureArea, EditCommand, EngineRequest, Injection, NetworkPolicy};
pub use secret::Secret;

use solstice_domain::geometry::Rect;
use solstice_domain::ids::{ProfileId, TabId};

/// Which storage a page uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StorageKind {
    Persistent(ProfileId),
    /// Kept in memory and forgotten when the last page using it closes.
    Ephemeral(ProfileId),
}

impl StorageKind {
    pub const fn profile(self) -> ProfileId {
        let (Self::Persistent(profile) | Self::Ephemeral(profile)) = self;
        profile
    }
}

/// Correlates a question of the engine with the answer of the user. A question is dropped when its
/// page goes elsewhere or closes; an answer that comes later is ignored.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RequestId(pub u64);

/// A freshly painted picture of a page. Pixels are premultiplied BGRA.
#[derive(Clone, Copy, Debug)]
pub struct PageFrame<'a> {
    pub tab: TabId,
    pub layer: FrameLayer,
    pub width: u32,
    pub height: u32,
    pub pixels: &'a [u8],
    /// Areas that changed since the previous frame, in physical pixels.
    pub damage: &'a [[u32; 4]],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FrameLayer {
    View,
    /// A drop-down drawn over the page (`<select>`); `None` once it closes.
    Popup(Option<Rect>),
}

/// Receives pictures as Chromium paints them.
pub trait FrameSink {
    fn paint(&mut self, frame: PageFrame<'_>);
}

pub trait WebEngine {
    fn request(&mut self, request: EngineRequest);
    /// Kept apart from [`Self::request`]: input takes the shortest path to the page.
    fn input(&mut self, tab: TabId, input: PageInput);
    fn cursor(&self, tab: TabId) -> Cursor;
    /// Where text is being composed, in page coordinates, to place the window of an input method.
    fn composition_area(&self, _tab: TabId) -> Option<Rect> {
        None
    }
    /// Lets Chromium work for a slice of time and returns what happened since the last call. To be
    /// called when the engine asks for it, and at least about thirty times per second.
    fn pump(&mut self, frames: &mut dyn FrameSink) -> Vec<EngineEvent>;
}
