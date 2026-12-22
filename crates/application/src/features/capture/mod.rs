//! Pictures of pages.

use crate::core::Context;
use crate::ports::engine::EngineEvent;
use crate::reply::Reply;
use solstice_domain::geometry::Rect;
use solstice_domain::ids::{BoardId, TabId};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq)]
pub enum CaptureCommand {
    /// Lets the user draw an area over the page.
    Start,
    /// In window coordinates, while it is drawn.
    Select(Rect),
    /// Takes the selected area.
    Take,
    TakeVisible,
    TakeFullPage,
    Copy,
    Save,
    /// `None` makes a new board.
    AddToBoard(Option<BoardId>),
    Cancel,
}

/// What the capture mode of a window is doing.
#[derive(Clone, Debug, PartialEq)]
pub struct Capture {
    pub tab: TabId,
    pub step: CaptureStep,
}

#[derive(Clone, Debug, PartialEq)]
pub enum CaptureStep {
    Selecting(Option<Rect>),
    Waiting,
    Done(Picture),
}

/// A picture held in memory until the user decides what to do with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    /// Distinguishes pictures without comparing them.
    pub id: u64,
    pub png: Arc<[u8]>,
    /// Address of the page.
    pub source: String,
}

pub(crate) fn handle(ctx: &mut Context<'_>, command: CaptureCommand) {
    let _ = (ctx, command);
}

pub(crate) fn on_engine(ctx: &mut Context<'_>, fact: &EngineEvent) {
    let _ = (ctx, fact);
}

pub(crate) fn on_reply(ctx: &mut Context<'_>, reply: Reply) {
    let _ = (ctx, reply);
}
