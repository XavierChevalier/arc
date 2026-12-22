//! The bar above the card: always there in a mini window, on demand in the others.

use super::{connection, frames, lettering, zoom};
use crate::Element;
use crate::accounts::Accounts;
use crate::frame::toolbar_has_system_buttons;
use crate::view::View;
use solstice_application::Command;
use solstice_application::features::browsing::PageCommand;
use solstice_application::features::command_bar::CommandBarCommand;
use solstice_application::features::permissions::SiteCommand;
use solstice_application::features::preview::PreviewCommand;
use solstice_application::features::windows::WindowCommand;
use solstice_application::state::{Overlay, WindowKind};
use solstice_domain::geometry::Rect as Area;
use solstice_domain::ids::TabId;
use solstice_domain::omnibox::CommandBarMode;
use solstice_domain::shortcuts::{Platform, ids};
use solstice_domain::web_address::{display_address, display_host, host_of};
use solstice_ui::controls::{ButtonLook, MenuItem, button, icon_button, menu};
use solstice_ui::motion;
use solstice_ui::prelude::*;
use std::borrow::Cow;

/// Room for the three buttons macOS keeps in the corner of a window.
const SYSTEM_BUTTONS: f32 = 66.0;
/// Room for those that the frame of a mini window draws over the end of the bar.
const OWN_BUTTONS: f32 = 78.0;

pub(super) fn view(view: &View<'_>, area: Area) -> Element {
    let tab = view.state.active_tab(view.window);
    let is_mini = view.window.kind == WindowKind::Mini;
    let on_mac = view.state.environment.platform == Platform::MacOs;
    let bar = row()
        .key(crate::TOOLBAR_KEY)
        .role(Role::Toolbar)
        .gap(2.0)
        .when(toolbar_has_system_buttons(view), |bar| {
            bar.padding_left(SYSTEM_BUTTONS)
        })
        .children(navigation(view, tab))
        .child(address(view, tab, is_mini));
    let bar = if is_mini {
        // Nothing else in this window can be used to move it.
        bar.on_press(WindowCommand::StartMoving.into())
            .on_double_click(WindowCommand::ToggleMaximized.into())
            .child(spacer())
            .children(tab.map(|_| destination(view)))
            .when(!on_mac && !view.window.fullscreen, |bar| {
                bar.padding_right(OWN_BUTTONS)
            })
    } else {
        bar
    };
    frames::placed(bar, area)
}

fn navigation(view: &View<'_>, tab: Option<TabId>) -> [Element; 3] {
    let words = view.words;
    let live = tab.and_then(|tab| Some((tab, &view.state.page(tab)?.page)));
    let control = |icon, label: Cow<'static, str>, id, command: PageCommand, enabled: bool| {
        let control = explained(
            view,
            icon_button(view.tokens(), icon, label.clone()),
            &label,
            id,
        );
        let command = live.map(|(tab, _)| Command::Page(tab, command));
        control
            .when_some(command, Element::on_click)
            .disabled(!enabled)
    };
    let can = |ask: fn(&solstice_domain::page::Page) -> bool| live.is_some_and(|(_, p)| ask(p));
    let reload = PageCommand::Reload {
        ignore_cache: false,
    };
    let reload = if can(|page| page.loading) {
        control(
            "close",
            words.page_stop_loading(),
            ids::STOP,
            PageCommand::Stop,
            true,
        )
    } else {
        control(
            "reload",
            words.page_reload(),
            ids::RELOAD,
            reload,
            live.is_some(),
        )
    };
    [
        control(
            "back",
            words.page_back(),
            ids::BACK,
            PageCommand::Back,
            can(|page| page.can_go_back),
        ),
        control(
            "forward",
            words.page_forward(),
            ids::FORWARD,
            PageCommand::Forward,
            can(|page| page.can_go_forward),
        ),
        reload,
    ]
}

/// Adds to the tooltip of a button the keys that do the same.
pub(super) fn explained(view: &View<'_>, control: Element, label: &str, action: &str) -> Element {
    let keys = view.state.keymap.shortcuts_of(action).first();
    let platform = view.state.environment.platform;
    let keys = keys.map(|keys| view.words.keys(*keys, platform));
    control.when_some(keys, |control, keys| {
        control.tooltip(format!("{label}  {keys}"))
    })
}

/// The address, which opens the command bar, with the panel about the site at its head.
fn address(view: &View<'_>, tab: Option<TabId>, is_mini: bool) -> Element {
    let tokens = view.tokens();
    let colors = tokens.colors;
    let url = tab
        .and_then(|tab| view.state.address(tab))
        .unwrap_or_default();
    let (words, mode) = if url.is_empty() {
        (view.words.page_no_address(), CommandBarMode::NewTab)
    } else {
        (view.words.page_edit_address(), CommandBarMode::EditAddress)
    };
    let shown = if url.is_empty() {
        lettering::muted(tokens, view.words.page_no_address()).truncate()
    } else {
        written_address(view, url)
    };
    let field = row()
        .role(Role::Button)
        .label(words)
        .value(display_address(url))
        .height(30.0)
        .fill_space()
        .padding_x(6.0)
        .radius(tokens.shapes.control_radius)
        .cursor(Cursor::Text)
        .when_focus_visible(|s| s.border(2.0, colors.accent))
        .on_click(CommandBarCommand::Open(mode).into())
        .child(shown.fill_space().decorative());
    row()
        .height(30.0)
        .fill_space()
        .min_width(96.0)
        .margin_left(4.0)
        .padding_left(2.0)
        .radius(tokens.shapes.control_radius)
        .fill(colors.surface)
        .transition(motion::TOUCH)
        .when_hovered(|s| s.fill(colors.selected))
        .when(is_mini, |pill| pill.max_width(560.0))
        .children(tab.and_then(|tab| about_site(view, tab)))
        .child(field)
        .children(tab.and_then(|tab| accounts(view, tab)))
        .children(
            tab.and_then(|tab| zoom::badge(view, tab))
                .map(|it| it.margin_right(5.0)),
        )
}

/// The host stands out: it is the part that says who is speaking. The rest gives way first, and a
/// host wider than the toolbar loses its start, which anybody can write.
fn written_address(view: &View<'_>, url: &str) -> Element {
    let tokens = view.tokens();
    let address = display_address(url);
    let host = host_of(url).map(|host| display_host(&host));
    let host = host.and_then(|host| {
        let start = address.find(&host)?;
        Some(start..start + host.len())
    });
    let Some(host) = host else {
        return lettering::muted(tokens, address).truncate();
    };
    let strong = Highlight {
        color: Some(tokens.colors.text),
        ..Highlight::default()
    };
    let (named, rest) = address.split_at(host.end);
    let named = lettering::muted(tokens, named.to_owned()).highlight([host], strong);
    let named = named.truncate_start().shrink(0.0).max_width(percent(100.0));
    let rest = lettering::muted(tokens, rest.to_owned()).truncate();
    row().clip().child(named).child(rest.fill_space())
}

/// Pages of the browser have nothing to tell.
fn about_site(view: &View<'_>, tab: TabId) -> Option<Element> {
    view.state.page(tab)?;
    let security = connection::security_of(view, tab)?;
    let (icon, color) = connection::emblem(view, security);
    let open = matches!(view.window.overlay, Some(Overlay::SitePanel));
    let about = icon_button(view.tokens(), icon, view.words.page_about_site())
        .width(28.0)
        .height(26.0)
        .color(color)
        .expanded(open)
        .on_click(SiteCommand::TogglePanel.into());
    Some(about)
}

fn accounts(view: &View<'_>, tab: TabId) -> Option<Element> {
    let accounts = Accounts::of(view, tab)?;
    let saved = icon_button(view.tokens(), "key", view.words.account_saved())
        .width(28.0)
        .height(26.0)
        .margin_right(2.0);
    Some(accounts.under(view, saved))
}

/// Moves the page of a mini window to a space: the usual one at once, the others from a menu.
fn destination(view: &View<'_>) -> Element {
    let spaces = view.state.workspace.spaces();
    let chosen = spaces.iter().find(|space| space.id == view.window.space);
    let chosen = chosen.or_else(|| spaces.first());
    let tokens = *view.tokens();
    let round = tokens.shapes.control_radius;
    let several = spaces.len() > 1;
    let keep = chosen.map(|space| {
        let label = view.words.page_keep_in(&space.name);
        button(&tokens, ButtonLook::Primary, label)
            .max_width(220.0)
            .on_click(PreviewCommand::SendToSpace(space.id).into())
            .when(several, |keep| {
                keep.corners(Corners([round, 0.0, 0.0, round]))
            })
    });
    let choices: Vec<_> = spaces
        .iter()
        .map(|space| (space.name.clone(), PreviewCommand::SendToSpace(space.id)))
        .collect();
    let others = several.then(|| {
        button(&tokens, ButtonLook::Primary, "")
            .width(26.0)
            .padding_x(0.0)
            .label(view.words.page_choose_space())
            .tooltip(view.words.page_choose_space())
            .corners(Corners([0.0, round, round, 0.0]))
            .child(icon("chevron-down").square(16.0).decorative())
            .popup(move || {
                let items = choices.iter().cloned();
                menu(
                    &tokens,
                    items.map(|(name, to)| MenuItem::new(name, to.into())),
                )
            })
    });
    row()
        .shrink(0.0)
        .margin_left(8.0)
        .gap(1.0)
        .children(keep)
        .children(others)
}
