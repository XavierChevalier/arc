//! Pictures of pages.

mod keeping;
mod selection;

pub use selection::{CapturePointer, Grip, GripKind, Selection};

use crate::core::Context;
use crate::features::toasts::{Message, Problem};
use crate::ports::engine::{CaptureArea, EngineEvent, EngineRequest};
use crate::reply::Reply;
use crate::state::{Overlay, State, Window};
use solstice_domain::geometry::{Point, Rect};
use solstice_domain::ids::{BoardId, TabId, WindowId};
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq)]
pub enum CaptureCommand {
    /// Lets the user draw an area over the page.
    Start,
    /// Draws, moves or resizes the area.
    Pointer(CapturePointer),
    /// Moves the area with the keyboard. Without one, chooses the middle of the page.
    Nudge(Point),
    /// Moves the bottom right corner of the area with the keyboard.
    Stretch(Point),
    /// Takes the selected area, or the visible part without one.
    Take,
    TakeVisible,
    TakeFullPage,
    Copy,
    /// The file is named after the local time.
    Save {
        utc_offset_minutes: i32,
    },
    /// `None` makes a new board.
    AddToBoard(Option<BoardId>),
    /// Shows a saved picture in its folder.
    Reveal(PathBuf),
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
    Selecting(Selection),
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

impl State {
    /// Where the captured page is, in the coordinates of the window.
    pub fn captured_page(&self, window: &Window) -> Option<Rect> {
        let tab = window.capture()?.tab;
        if window.preview.is_some_and(|preview| preview.tab == tab) {
            return Some(self.preview_rect(window));
        }
        let index = self
            .active_panes(window)
            .iter()
            .position(|pane| *pane == tab)?;
        let layout = self.layout(window);
        let pane = layout.panes.iter().find(|pane| pane.index == index)?;
        Some(pane.rect)
    }
}

pub(crate) fn handle(ctx: &mut Context<'_>, command: CaptureCommand) {
    match command {
        CaptureCommand::Start => start(ctx),
        CaptureCommand::Pointer(pointer) => {
            select(ctx, |selection, page| selection.point(pointer, page));
        }
        CaptureCommand::Nudge(by) => select(ctx, |selection, page| selection.nudge(by, page)),
        CaptureCommand::Stretch(by) => select(ctx, |selection, page| selection.stretch(by, page)),
        CaptureCommand::Take => take_selection(ctx),
        CaptureCommand::TakeVisible => take(ctx, CaptureArea::Viewport),
        CaptureCommand::TakeFullPage => take(ctx, CaptureArea::FullPage),
        CaptureCommand::Copy => keeping::copy(ctx),
        CaptureCommand::Save { utc_offset_minutes } => keeping::save(ctx, utc_offset_minutes),
        CaptureCommand::AddToBoard(board) => keeping::add_to_board(ctx, board),
        CaptureCommand::Reveal(path) => keeping::reveal(ctx, path),
        CaptureCommand::Cancel => close(ctx),
    }
}

fn start(ctx: &mut Context<'_>) {
    if let Some(tab) = page_to_capture(ctx) {
        show(ctx, tab, CaptureStep::Selecting(Selection::default()));
    }
}

/// Only pages of the web have a picture: the engine does not draw those of the browser.
fn page_to_capture(ctx: &mut Context<'_>) -> Option<TabId> {
    let tab = ctx
        .window()
        .and_then(|window| ctx.state.seen_tab(window))
        .filter(|tab| ctx.state.page(*tab).is_some());
    if tab.is_none() {
        ctx.say(Message::Problem(Problem::NothingToCapture));
    }
    tab
}

fn show(ctx: &mut Context<'_>, tab: TabId, step: CaptureStep) {
    if let Some(window) = ctx.window_mut() {
        window.overlay = Some(Overlay::Capture(Capture { tab, step }));
    }
}

fn close(ctx: &mut Context<'_>) {
    if let Some(window) = ctx.window_mut()
        && window.capture().is_some()
    {
        window.overlay = None;
    }
}

fn select(ctx: &mut Context<'_>, change: impl FnOnce(&mut Selection, Rect)) {
    let page = ctx
        .window()
        .and_then(|window| ctx.state.captured_page(window));
    let step = ctx.window_mut().and_then(step_mut);
    if let (Some(page), Some(CaptureStep::Selecting(selection))) = (page, step) {
        change(selection, page);
    }
}

fn step_mut(window: &mut Window) -> Option<&mut CaptureStep> {
    match &mut window.overlay {
        Some(Overlay::Capture(capture)) => Some(&mut capture.step),
        _ => None,
    }
}

fn take_selection(ctx: &mut Context<'_>) {
    let region = ctx.window().and_then(|window| {
        let capture = window.capture()?;
        let CaptureStep::Selecting(selection) = &capture.step else {
            return None;
        };
        let page = ctx.state.captured_page(window)?;
        let zoom = ctx.state.page(capture.tab)?.page.zoom as f32;
        Some(selection.region(page, zoom))
    });
    if let Some(region) = region {
        take(ctx, region.unwrap_or(CaptureArea::Viewport));
    }
}

fn take(ctx: &mut Context<'_>, area: CaptureArea) {
    let chosen = ctx.window().and_then(Window::capture).cloned();
    let tab = match chosen {
        Some(Capture {
            tab,
            step: CaptureStep::Selecting(_),
        }) => Some(tab),
        // The picture before this one is still there, or on its way.
        Some(_) => None,
        None => page_to_capture(ctx),
    };
    if let Some(tab) = tab {
        show(ctx, tab, CaptureStep::Waiting);
        ctx.engine(EngineRequest::Capture { tab, area });
    }
}

pub(crate) fn on_engine(ctx: &mut Context<'_>, fact: &EngineEvent) {
    match fact {
        EngineEvent::Captured { tab, png } => {
            if let Some(window) = window_capturing(ctx, *tab, |step| *step == CaptureStep::Waiting)
            {
                ctx.window = window;
                receive(ctx, *tab, png);
            }
        }
        EngineEvent::Closed { tab } => {
            let interrupted = |step: &CaptureStep| !matches!(step, CaptureStep::Done(_));
            if let Some(window) = window_capturing(ctx, *tab, interrupted) {
                ctx.window = window;
                close(ctx);
            }
        }
        _ => {}
    }
}

fn window_capturing(
    ctx: &Context<'_>,
    tab: TabId,
    at: impl Fn(&CaptureStep) -> bool,
) -> Option<WindowId> {
    let mut windows = ctx.state.windows.values();
    let window = windows.find(|window| {
        window
            .capture()
            .is_some_and(|capture| capture.tab == tab && at(&capture.step))
    })?;
    Some(window.id)
}

fn receive(ctx: &mut Context<'_>, tab: TabId, png: &[u8]) {
    if png.is_empty() {
        close(ctx);
        ctx.say(Message::Problem(Problem::CaptureFailed));
        return;
    }
    let picture = Picture {
        id: ctx.state.ids.allocate(),
        png: png.into(),
        source: ctx.state.address(tab).unwrap_or_default().to_owned(),
    };
    show(ctx, tab, CaptureStep::Done(picture));
}

pub(crate) fn on_reply(ctx: &mut Context<'_>, reply: Reply) {
    keeping::saved(ctx, reply);
}
