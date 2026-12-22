//! The thin bar at the top of a page that loads.
//!
//! Views have no memory, so the bar has no life of its own: it is a strip as wide as the page, held
//! back by a soft spring. It starts from nothing, slows down as it gets closer to what the engine
//! reported, and runs to the end when the page is there.

use crate::Element;
use crate::view::View;
use solstice_domain::ids::TabId;
use solstice_ui::prelude::*;

const HEIGHT: f32 = 3.0;
/// What a page that has just started is credited with: something must happen at once.
const HEAD_START: f32 = 0.12;
/// The bar never looks finished while it is not.
const ALMOST: f32 = 0.96;

const ADVANCE: motion::Motion = motion::Motion::spring(42.0, 14.0);
const FINISH: motion::Motion = motion::Motion::Tween { millis: 340.0 };

pub(super) fn bar(view: &View<'_>, tab: TabId, width: f32) -> Option<Element> {
    let page = &view.state.page(tab)?.page;
    if !page.loading {
        return None;
    }
    let accent = view.tokens().colors.accent;
    let done = shown(page.progress);
    let tail = [(0.0, accent.alpha(0.25)), (0.7, accent), (1.0, accent)];
    let strip = row()
        .key("loading")
        .role(Role::ProgressIndicator)
        .label(view.words.page_loading())
        .amount(done, 0.0..=1.0)
        .absolute()
        .top(0.0)
        .left(0.0)
        .size(width, HEIGHT)
        .corners(Corners([0.0, HEIGHT, HEIGHT, 0.0]))
        .fill(linear_gradient(90.0, tail))
        .ignore_pointer()
        .offset((done - 1.0) * width, 0.0)
        .transition_of([Property::Offset], ADVANCE)
        .enter(Presence::fade().slide(-done * width, 0.0), ADVANCE)
        .exit(Presence::fade().slide((1.0 - done) * width, 0.0), FINISH);
    Some(strip)
}

fn shown(progress: f32) -> f32 {
    let progress = if progress.is_finite() { progress } else { 0.0 };
    HEAD_START + (ALMOST - HEAD_START) * progress.clamp(0.0, 1.0)
}
