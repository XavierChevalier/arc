//! The edge of the sidebar, which makes it wider or narrower.

use crate::Element;
use crate::view::View;
use solstice_application::Command;
use solstice_application::features::sidebar::SidebarCommand;
use solstice_domain::layout::{GAP, SIDEBAR_MAX_WIDTH, SIDEBAR_MIN_WIDTH, SIDEBAR_WIDTH};
use solstice_domain::settings::SidebarSide;
use solstice_ui::prelude::*;

/// Pixels added or removed by an arrow key.
const STEP: f32 = 16.0;

pub(super) fn view(view: &View<'_>) -> Element {
    let bounds = view.layout.sidebar.unwrap_or(view.layout.floating_sidebar);
    let side = view.state.settings.sidebar_side;
    let accent = view.tokens().colors.accent;
    // Held by its middle, in the gap between the sidebar and the card.
    let width_at = move |pointer: f32| match side {
        SidebarSide::Left => pointer - GAP / 2.0 - bounds.x,
        SidebarSide::Right => bounds.right() - GAP / 2.0 - pointer,
    };
    let (wider, narrower) = match side {
        SidebarSide::Left => (Key::ArrowRight, Key::ArrowLeft),
        SidebarSide::Right => (Key::ArrowLeft, Key::ArrowRight),
    };
    let edge = column()
        .key("sidebar-edge")
        .absolute()
        .top(0.0)
        .bottom(0.0)
        .width(GAP)
        .align(Align::Center)
        .cursor(Cursor::ResizeHorizontal)
        .role(Role::Splitter)
        .label(view.words.sidebar_width())
        .amount(bounds.width, SIDEBAR_MIN_WIDTH..=SIDEBAR_MAX_WIDTH)
        .focusable()
        .on_drag(move |drag| resize(width_at(drag.position.x)))
        .on_double_click(resize(SIDEBAR_WIDTH))
        .on_key(wider, resize(bounds.width + STEP))
        .on_key(narrower, resize(bounds.width - STEP))
        .hover_group()
        .child(
            column()
                .width(3.0)
                .margin_y(12.0)
                .grow(1.0)
                .radius(1.5)
                .fill(accent)
                .opacity(0.0)
                .transition(motion::TOUCH)
                .when_group_hovered(|s| s.opacity(0.7)),
        )
        .when_focus_visible(|s| s.border(2.0, accent).radius(GAP / 2.0));
    match side {
        SidebarSide::Left => edge.right(-GAP),
        SidebarSide::Right => edge.left(-GAP),
    }
}

fn resize(width: f32) -> Command {
    SidebarCommand::SetWidth(width.clamp(SIDEBAR_MIN_WIDTH, SIDEBAR_MAX_WIDTH)).into()
}
