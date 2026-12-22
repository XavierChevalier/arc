//! Choosing an area of a page, then what to do with its picture.

mod selecting;
mod taken;

use crate::Element;
use crate::view::View;
use solstice_application::Command;
use solstice_application::features::capture::{Capture, CaptureCommand, CaptureStep};
use solstice_domain::geometry::Rect as Area;
use solstice_ui::controls::{icon_button, panel, progress_ring, vertical_separator};
use solstice_ui::prelude::*;

/// Between the strip of buttons and the bottom of the page.
const AIR: f32 = 20.0;

pub(crate) fn view(view: &View<'_>, capture: &Capture) -> Element {
    let page = view.state.captured_page(view.window);
    let page = page.unwrap_or(view.layout.card);
    let content = match &capture.step {
        CaptureStep::Selecting(selection) => selecting::view(view, capture.tab, *selection, page),
        CaptureStep::Waiting => waiting(view, page),
        CaptureStep::Done(picture) => taken::view(view, picture),
    };
    column()
        .key("capture")
        .role(Role::Dialog)
        .label(view.words.capture())
        .absolute()
        .inset(0.0)
        .focus_trap()
        .on_escape(CaptureCommand::Cancel.into())
        .presence(Presence::fade(), motion::FADE)
        .child(content)
}

fn waiting(view: &View<'_>, page: Area) -> Element {
    let ring = progress_ring(view.tokens(), view.words.taking_picture(), None);
    let strip = strip(view)
        .key("waiting")
        .live()
        .gap(10.0)
        .padding_x(14.0)
        .child(ring.square(16.0))
        .child(text(view.words.taking_picture()).single_line())
        .child(cancel(view));
    // Nothing may be pressed in the page meanwhile: what moves is not what was asked for.
    over_page(page).child(strip)
}

/// A strip of buttons, over the page.
fn strip(view: &View<'_>) -> Element {
    panel(view.tokens())
        .direction(Direction::Row)
        .align(Align::Center)
        .padding(6.0)
        .gap(4.0)
        .shrink(0.0)
}

/// Where the page is. Its strip of buttons stands at the bottom.
fn over_page(page: Area) -> Element {
    row()
        .absolute()
        .left(page.x)
        .top(page.y)
        .size(page.width, page.height)
        .padding(AIR)
        .align(Align::End)
        .justify(Justify::Center)
}

/// Before the button that closes a strip.
fn divider(view: &View<'_>) -> Element {
    vertical_separator(view.tokens())
        .align_self(Align::Center)
        .height(20.0)
        .margin_x(4.0)
}

fn cancel(view: &View<'_>) -> Element {
    icon_button(view.tokens(), "close", view.words.close_capture())
        .key("cancel")
        .on_click(Command::from(CaptureCommand::Cancel))
}
