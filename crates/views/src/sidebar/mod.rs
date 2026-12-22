//! Favourites, pinned items, tabs of the day, and the horizon of spaces.
//!
//! What is drawn later than the view, rows once in sight and menus once open, keeps a [`Kit`] and
//! its own facts instead of the state.

mod address;
mod downloads;
mod drag;
mod edge;
pub(crate) mod face;
mod favorites;
mod glyphs;
mod heading;
mod horizon;
mod kit;
mod list;
mod menus;
mod navigation;
mod parts;
mod playing;
mod spaces;
mod strip;

pub use drag::DraggedItems;
pub(crate) use drag::in_hand;
pub(crate) use glyphs::{GLYPHS, glyph};
pub(crate) use parts::small_button;
pub(crate) use strip::Strip;

use crate::Element;
use crate::look::Look;
use crate::view::View;
use kit::Kit;
use solstice_application::Command;
use solstice_application::features::sidebar::SidebarCommand;
use solstice_application::features::spaces::SpaceCommand;
use solstice_application::features::windows::WindowCommand;
use solstice_domain::geometry::Rect as Area;
use solstice_domain::layout::{CARD_RADIUS, SidebarPeek};
use solstice_domain::settings::SidebarSide;
use solstice_ui::prelude::*;

/// Space between the parts, from top to bottom.
const GAP: f32 = 8.0;
/// How far the ground of a floating sidebar goes beyond what it holds.
const BLEED: f32 = 6.0;

pub(crate) fn view(view: &View<'_>, strip: Strip) -> Element {
    let resting = view.layout.sidebar.unwrap_or(view.layout.floating_sidebar);
    let peek = SidebarPeek {
        window: view.window.size,
        side: view.state.settings.sidebar_side,
        resting,
    };
    let zone = peek.stay_zone();
    let hidden = view.layout.sidebar.is_none();
    let floating = !hidden && !view.window.sidebar.docked;
    let [come, go]: [Command; 2] = [true, false].map(|shown| SidebarCommand::Peek(shown).into());
    let shown = (!hidden).then(|| {
        panel(view, strip, resting.width, floating)
            .absolute()
            .left(resting.x - zone.x)
            .top(resting.y - zone.y)
            .size(resting.width, resting.height)
    });
    let calls = hidden && view.window.covering_tab.is_none();
    let caller = calls.then(|| caller(peek.reveal_zone(), zone, come.clone()));
    column()
        .key("sidebar-zone")
        .absolute()
        .left(zone.x)
        .top(zone.y)
        .size(zone.width, zone.height)
        // A sidebar that floats stays as long as someone is using it.
        .when(floating, |zone| zone.on_linger(come, go))
        .children(shown)
        .children(caller)
}

/// The strip along the edge of the window that calls a hidden sidebar.
fn caller(strip: Area, zone: Area, come: Command) -> Element {
    column()
        .key("sidebar-caller")
        .absolute()
        .left(strip.x - zone.x)
        .top(strip.y - zone.y)
        .size(strip.width, strip.height)
        .on_linger(come.clone(), come)
}

fn panel(view: &View<'_>, strip: Strip, width: f32, floating: bool) -> Element {
    let kit = Kit::new(view);
    let away = match view.state.settings.sidebar_side {
        SidebarSide::Left => -width - 3.0 * GAP,
        SidebarSide::Right => width + 3.0 * GAP,
    };
    let menu = menus::of_empty_area(&kit);
    column()
        .key(crate::SIDEBAR_KEY)
        .role(Role::Navigation)
        .label(view.words.sidebar_name())
        .gap(GAP)
        .presence(Presence::fade().slide(away, 0.0), motion::SIDEBAR)
        .on_press(WindowCommand::StartMoving.into())
        .on_double_click(WindowCommand::ToggleMaximized.into())
        .on_swipe(|swipe| match swipe {
            Swipe::Moved(by) => SpaceCommand::Swipe(by).into(),
            Swipe::Ended(speed) => SpaceCommand::EndSwipe(speed).into(),
        })
        .context_menu(move || menu.open())
        .children(floating.then(|| ground(view.look)))
        .child(navigation::view(view, &kit))
        .child(address::view(view, &kit))
        .child(favorites::view(view, &kit))
        .child(spaces::view(view, &kit, strip, width))
        .children(playing::view(view, &kit))
        .children(downloads::view(view, &kit))
        .child(horizon::view(view, &kit, strip, width))
        .child(edge::view(view))
}

/// Behind a sidebar that floats over the page: the sky, in a sheet of its own.
fn ground(look: &Look) -> Element {
    let colors = look.tokens.colors;
    column()
        .key("ground")
        .absolute()
        .inset(-BLEED)
        .radius(CARD_RADIUS + BLEED / 2.0)
        .fill(look.sky())
        .border(1.0, colors.separator)
        .shadow(Shadow {
            color: colors.shadow,
            blur: 28.0,
            spread: 0.0,
            offset: [0.0, 8.0],
        })
        .ignore_pointer()
}
