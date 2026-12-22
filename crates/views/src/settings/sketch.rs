//! A window of Solstice seen from afar: what a choice of light looks like, in the sky of the space.

use crate::Element;
use crate::look::Look;
use solstice_domain::settings::SidebarSide;
use solstice_ui::prelude::*;

pub(super) const WIDTH: f32 = 188.0;
pub(super) const HEIGHT: f32 = 118.0;
const RADIUS: f32 = 10.0;

const MARGIN: f32 = 8.0;
const SIDEBAR: f32 = 40.0;
/// Between the sidebar and the page.
const GAP: f32 = 7.0;

/// What the user chose and shows from this far.
#[derive(Clone, Copy)]
pub(super) struct Arrangement {
    pub(super) side: SidebarSide,
    pub(super) toolbar: bool,
}

impl Arrangement {
    fn sidebar_left(self) -> f32 {
        match self.side {
            SidebarSide::Left => MARGIN,
            SidebarSide::Right => WIDTH - MARGIN - SIDEBAR,
        }
    }

    fn page_left(self) -> f32 {
        match self.side {
            SidebarSide::Left => MARGIN + SIDEBAR + GAP,
            SidebarSide::Right => MARGIN,
        }
    }
}

/// The frame of the pictures, whatever they show.
pub(super) fn frame() -> Element {
    row()
        .size(WIDTH, HEIGHT)
        .shrink(0.0)
        .radius(RADIUS)
        .clip()
        .decorative()
}

pub(super) fn window(look: &Look, arrangement: Arrangement) -> Element {
    row()
        .size(WIDTH, HEIGHT)
        .shrink(0.0)
        .fill(look.sky())
        .child(sidebar(look, arrangement))
        .child(page(look, arrangement))
}

/// By day at first, by night at the end.
pub(super) fn both(day: &Look, night: &Look, arrangement: Arrangement) -> Element {
    let half = WIDTH / 2.0;
    let night = row()
        .absolute()
        .top(0.0)
        .left(half)
        .size(half, HEIGHT)
        .clip()
        .child(window(night, arrangement).absolute().top(0.0).left(-half));
    row()
        .size(WIDTH, HEIGHT)
        .child(window(day, arrangement))
        .child(night)
}

fn line(width: f32, color: Color) -> Element {
    row().size(width, 4.0).radius(2.0).fill(color)
}

fn sidebar(look: &Look, arrangement: Arrangement) -> Element {
    let colors = look.tokens.colors;
    let quiet = colors.text.alpha(0.3);
    let chosen = row()
        .size(SIDEBAR, 10.0)
        .radius(3.0)
        .gap(4.0)
        .fill(colors.selected)
        .child(row().size(1.5, 6.0).radius(0.75).fill(colors.accent))
        .child(line(22.0, colors.text.alpha(0.7)));
    let sun = row().square(7.0).radius(3.5).fill(colors.accent);
    let horizon = row()
        .size(SIDEBAR, 1.0)
        .margin_top(1.5)
        .fill(colors.text.alpha(0.25));
    column()
        .absolute()
        .top(MARGIN + 3.0)
        .bottom(MARGIN)
        .left(arrangement.sidebar_left())
        .width(SIDEBAR)
        .gap(5.0)
        .transition_of([Property::Inset], motion::PANELS)
        .child(chosen)
        .child(line(28.0, quiet).margin_left(5.5))
        .child(line(19.0, quiet).margin_left(5.5))
        .child(line(24.0, quiet).margin_left(5.5))
        .child(spacer())
        .child(column().align(Align::Center).child(sun).child(horizon))
}

fn page(look: &Look, arrangement: Arrangement) -> Element {
    let colors = look.tokens.colors;
    let width = WIDTH - 2.0 * MARGIN - SIDEBAR - GAP;
    let toolbar = arrangement.toolbar.then(|| {
        line(width - 24.0, colors.text.alpha(0.16))
            .key("toolbar")
            .margin_bottom(3.0)
            .presence(Presence::fade().collapse(), motion::PANELS)
    });
    let words = [58.0, 92.0, 80.0, 88.0, 50.0].map(|width| line(width, colors.text.alpha(0.13)));
    column()
        .absolute()
        .top(MARGIN)
        .left(arrangement.page_left())
        .size(width, HEIGHT - 2.0 * MARGIN)
        .radius(6.0)
        .padding(12.0)
        .gap(8.0)
        .align(Align::Start)
        .fill(colors.panel)
        .shadow(Shadow {
            color: colors.shadow,
            blur: 6.0,
            spread: 0.0,
            offset: [0.0, 1.0],
        })
        .transition_of([Property::Inset], motion::PANELS)
        .children(toolbar)
        .child(line(38.0, colors.text.alpha(0.55)).margin_bottom(2.0))
        .children(words)
}
