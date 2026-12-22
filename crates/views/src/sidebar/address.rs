//! The address pill: which site is on screen, and whether to trust it.

use super::kit::Kit;
use super::parts::{on_approach, small_button};
use crate::Element;
use crate::accounts::Accounts;
use crate::stage::connection::security_of;
use crate::stage::zoom;
use crate::view::View;
use solstice_application::Command;
use solstice_application::features::command_bar::CommandBarCommand;
use solstice_application::features::permissions::SiteCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_application::features::tweaks::TweakCommand;
use solstice_domain::ids::TabId;
use solstice_domain::omnibox::CommandBarMode;
use solstice_domain::page::{ConnectionSecurity, Page};
use solstice_domain::shortcuts::{action, ids};
use solstice_domain::web_address::{brief_address, display_host, host_of};
use solstice_ui::prelude::*;
use std::borrow::Cow;

const HEIGHT: f32 = 34.0;

pub(super) fn view(view: &View<'_>, kit: &Kit) -> Element {
    let tab = view.state.active_tab(view.window);
    let content = match tab {
        Some(tab) => site(view, kit, tab),
        None => vec![hint(view)],
    };
    let mode = if tab.is_some() {
        CommandBarMode::EditAddress
    } else {
        CommandBarMode::NewTab
    };
    let label = match tab.and_then(|tab| view.state.address(tab)) {
        Some(address) => view.words.sidebar_address_of(&brief_address(address)),
        None => view.words.sidebar_address_hint(),
    };
    let colors = kit.tokens.colors;
    let page = tab.and_then(|tab| view.state.page(tab));
    row()
        .key("address")
        .height(HEIGHT)
        .shrink(0.0)
        .padding_x(6.0)
        .gap(4.0)
        .radius(HEIGHT / 2.0)
        .clip()
        .fill(colors.surface)
        .border(1.0, colors.separator.alpha(0.7))
        .cursor(Cursor::Text)
        .role(Role::Button)
        .label(label)
        .hover_group()
        .transition(motion::TOUCH)
        .when_hovered(|s| s.border(1.0, colors.separator))
        .when_focus_visible(|s| s.border(2.0, colors.accent))
        .on_click(CommandBarCommand::Open(mode).into())
        .children(content)
        .children(page.and_then(|live| loading_line(kit, &live.page)))
}

fn hint(view: &View<'_>) -> Element {
    let colors = view.tokens().colors;
    row()
        .fill_space()
        .gap(6.0)
        .padding_x(4.0)
        .color(colors.text_muted)
        .child(icon("search").square(16.0).decorative())
        .child(text(view.words.sidebar_address_hint()).truncate().grow(1.0))
}

fn site(view: &View<'_>, kit: &Kit, tab: TabId) -> Vec<Element> {
    let page = view.state.page(tab).map(|live| &live.page);
    let internal = view.state.internal_page(tab).is_some();
    let security = security_of(view, tab).unwrap_or_default();
    let mut parts = vec![
        connection(view, kit, security, page.is_some()),
        name(view, tab)
            .weight(500)
            .fill_space()
            .cursor(Cursor::Text),
    ];
    if page.is_some() && !internal {
        let copy = action(ids::COPY_ADDRESS)
            .map(|action| view.words.action(action.label_key, None))
            .unwrap_or_default();
        let copy = small_button(&kit.tokens, "copy", copy)
            .key("copy")
            .on_click(TabCommand::CopyAddress(tab).into());
        let tweak = small_button(&kit.tokens, "brush", view.words.sidebar_tweak_site())
            .key("tweak")
            .on_click(TweakCommand::Edit(tab).into());
        parts.extend([on_approach(copy), on_approach(tweak)]);
    }
    // Last: those that unfold would push them from under the pointer.
    parts.extend(Accounts::of(view, tab).map(|accounts| {
        let saved = small_button(&kit.tokens, "key", view.words.account_saved());
        accounts.under(view, saved.key("accounts"))
    }));
    parts.extend(zoom::badge(view, tab));
    parts
}

/// The site rather than the address: it is what tells whom one is talking to. When it is too long
/// its end stays, the part nobody else can have.
fn name(view: &View<'_>, tab: TabId) -> Element {
    let address = view.state.address(tab).unwrap_or_default();
    match host_of(address).filter(|host| !host.is_empty()) {
        Some(host) if view.state.internal_page(tab).is_none() => {
            text(display_host(&host)).truncate_start()
        }
        _ => {
            let title = view.state.workspace_of(view.window).display_title(tab);
            let title = title.filter(|_| view.state.internal_page(tab).is_some());
            let name = title.map_or_else(|| brief_address(address).into_owned(), Cow::into_owned);
            text(name).truncate()
        }
    }
}

/// The state of the connection; opens what there is to know about the site.
fn connection(view: &View<'_>, kit: &Kit, security: ConnectionSecurity, loaded: bool) -> Element {
    let colors = kit.tokens.colors;
    let words = view.words;
    let (name, state, color) = match security {
        // Nobody knows anything about a page that is not there.
        _ if !loaded && security != ConnectionSecurity::Internal => {
            return row()
                .square(super::parts::SMALL)
                .shrink(0.0)
                .centered()
                .color(colors.text_muted)
                .child(icon("globe").square(15.0).decorative());
        }
        ConnectionSecurity::Secure => ("lock", words.sidebar_connection_secure(), None),
        ConnectionSecurity::Insecure => (
            "lock-open",
            words.sidebar_connection_insecure(),
            Some(colors.warning),
        ),
        ConnectionSecurity::Broken => (
            "warning",
            words.sidebar_connection_broken(),
            Some(colors.danger),
        ),
        ConnectionSecurity::Local => ("screen", words.sidebar_connection_local(), None),
        ConnectionSecurity::Internal => ("sun", words.sidebar_connection_internal(), None),
    };
    let button = small_button(&kit.tokens, name, words.sidebar_site_panel_of(&state))
        .key("connection")
        .when_some(color, Element::color);
    if security == ConnectionSecurity::Internal {
        return button.disabled(true);
    }
    let command: Command = SiteCommand::TogglePanel.into();
    button.on_click(command)
}

/// Along the flat part of the bottom of the pill while the page arrives.
fn loading_line(kit: &Kit, page: &Page) -> Option<Element> {
    let accent = kit.tokens.colors.accent;
    page.loading.then(|| {
        gauge(
            page.progress.clamp(0.04, 1.0),
            motion::ROWS,
            move |done, rect, scene| {
                scene.push(solstice_ui::scene::Command::Quad(
                    solstice_ui::scene::Quad {
                        rect: Rect::new(rect.x, rect.y, rect.width * done, rect.height),
                        corners: Corners::all(rect.height / 2.0),
                        fill: accent.into(),
                        border: None,
                        shadow: None,
                    },
                ));
            },
        )
        .key("loading")
        .absolute()
        .left(HEIGHT / 2.0)
        .right(HEIGHT / 2.0)
        .bottom(0.0)
        .height(2.0)
        .presence(Presence::fade(), motion::FADE)
        .decorative()
    })
}
