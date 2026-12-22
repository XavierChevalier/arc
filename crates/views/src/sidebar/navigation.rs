//! The first row: the buttons of the window, the sidebar, back, forward, reload.

use super::kit::Kit;
use crate::view::View;
use crate::{Element, frame};
use solstice_application::Command;
use solstice_application::features::browsing::PageCommand;
use solstice_application::features::sidebar::SidebarCommand;
use solstice_domain::settings::SidebarSide;
use solstice_domain::shortcuts::{action, ids};
use solstice_ui::controls::icon_button;
use solstice_ui::prelude::*;

/// The buttons still fit in the narrowest sidebar next to those of the window.
const SIDE: f32 = 26.0;

pub(super) fn view(view: &View<'_>, kit: &Kit) -> Element {
    let controls = frame::window_controls(view);
    let first = view.state.settings.sidebar_side == SidebarSide::Left;
    // The buttons of the window stay in its corner.
    let (before, after) = if first {
        (controls, None)
    } else {
        (None, controls)
    };
    row()
        .key("navigation")
        .height(28.0)
        .shrink(0.0)
        .gap(1.0)
        .children(before)
        .child(toggle(view, kit))
        .child(spacer())
        .children(page_buttons(view, kit))
        .children(after)
}

fn toggle(view: &View<'_>, kit: &Kit) -> Element {
    let (label, command) = if view.window.sidebar.docked {
        (view.words.sidebar_hide(), SidebarCommand::Toggle)
    } else {
        (view.words.sidebar_keep(), SidebarCommand::Toggle)
    };
    icon_button(&kit.tokens, "sidebar", label)
        .key("toggle")
        .square(SIDE)
        .margin_left(4.0)
        .on_click(command.into())
}

fn page_buttons(view: &View<'_>, kit: &Kit) -> [Element; 3] {
    let tab = view.state.active_tab(view.window);
    let page = tab.and_then(|tab| view.state.page(tab));
    let page = page.map(|live| &live.page);
    let command = |command: PageCommand| tab.map(|tab| Command::Page(tab, command));
    let button = |name: &'static str, id: &str, command: Option<Command>| {
        let label = action(id).map(|action| view.words.action(action.label_key, None));
        icon_button(&kit.tokens, name, label.unwrap_or_default())
            .key(id.to_owned())
            .square(SIDE)
            .disabled(command.is_none())
            .when_some(command, Element::on_click)
    };
    let back = page.is_some_and(|page| page.can_go_back);
    let forward = page.is_some_and(|page| page.can_go_forward);
    let last = if page.is_some_and(|page| page.loading) {
        button("close", ids::STOP, command(PageCommand::Stop))
    } else {
        let reload = PageCommand::Reload {
            ignore_cache: false,
        };
        let command = command(reload).filter(|_| page.is_some());
        button("reload", ids::RELOAD, command)
    };
    [
        button(
            "back",
            ids::BACK,
            command(PageCommand::Back).filter(|_| back),
        ),
        button(
            "forward",
            ids::FORWARD,
            command(PageCommand::Forward).filter(|_| forward),
        ),
        last,
    ]
}
