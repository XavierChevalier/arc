//! About the site on screen: is it safe, what is it allowed to do, what does it keep.

mod permissions;

use crate::Element;
use crate::stage::{connection, frames, lettering, names};
use crate::view::View;
use solstice_application::Command;
use solstice_application::features::permissions::SiteCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_application::features::tweaks::TweakCommand;
use solstice_domain::geometry::Rect as Area;
use solstice_domain::ids::TabId;
use solstice_domain::page::ConnectionSecurity;
use solstice_domain::settings::SidebarSide;
use solstice_domain::web_address::{host_of, origin_of, without_www};
use solstice_ui::controls::{popover, separator, switch};
use solstice_ui::motion;
use solstice_ui::prelude::*;
use std::borrow::Cow;

type Written = Cow<'static, str>;

const WIDTH: f32 = 320.0;
const INSET: f32 = 8.0;
/// Every line of the panel starts with a picture of this size: their words line up.
const PICTO: f32 = 18.0;
/// Under the menus the panel may open.
const LAYER: i16 = 800;

pub(crate) fn view(view: &View<'_>) -> Option<Element> {
    let tab = view.state.active_tab(view.window)?;
    let security = connection::security_of(view, tab)?;
    let url = view.state.address(tab).unwrap_or_default();
    let close = Command::from(SiteCommand::TogglePanel);
    let site = Site {
        tab,
        host: host_of(url).filter(|_| security != ConnectionSecurity::Internal),
        origin: origin_of(url),
    };
    let name = names::site_of(view, tab).filter(|_| site.host.is_some());
    let name = name.unwrap_or_else(|| names::title_of(view, tab));
    let left = view.state.settings.sidebar_side == SidebarSide::Left;
    let panel = popover(view.tokens())
        .key("site")
        .role(Role::Dialog)
        .label(view.words.site_panel(&name))
        .absolute()
        .top(INSET)
        .width(WIDTH)
        .max_height(percent(96.0))
        .scroll_y()
        .padding(8.0)
        .gap(6.0)
        .transform_origin(if left { 0.0 } else { 1.0 }, 0.0)
        // What is around it comes at the same time.
        .enter(
            Presence::fade()
                .scale(0.96)
                .slide(0.0, -4.0)
                .with_parent(),
            motion::PANELS,
        )
        .focusable()
        .autofocus()
        .focus_trap()
        .on_escape(close.clone())
        .child(header(view, tab, name))
        .child(
            column()
                .child(safety(view, security))
                .children(protection(view, &site)),
        )
        .children(permissions::view(view, &site))
        .child(separator(view.tokens()))
        .child(actions(view, &site));
    let panel = if left {
        panel.left(INSET)
    } else {
        panel.right(INSET)
    };
    // Whatever is pressed elsewhere closes the panel, and does nothing else.
    let window = view.window.size;
    let veil = frames::placed(row(), Area::new(0.0, 0.0, window.width, window.height));
    let ground = frames::placed(column().child(panel), view.layout.card);
    Some(
        column()
            .key("site-ground")
            .absolute()
            .inset(0.0)
            .layer(LAYER)
            .exit(Presence::fade(), motion::FADE)
            .child(veil.on_press(close))
            .child(ground),
    )
}

/// What is known of the page on screen. Pages of the browser have no host.
struct Site {
    tab: TabId,
    host: Option<String>,
    origin: Option<String>,
}

fn header(view: &View<'_>, tab: TabId, name: String) -> Element {
    row()
        .align(Align::Center)
        .gap(10.0)
        .padding_x(8.0)
        .padding_top(6.0)
        .child(names::favicon(view, tab, PICTO))
        .child(
            lettering::title(view.tokens(), name)
                .heading(1)
                .fill_space()
                .max_lines(3),
        )
}

fn safety(view: &View<'_>, security: ConnectionSecurity) -> Element {
    let words = view.words;
    let tokens = view.tokens();
    let (title, hint) = match security {
        ConnectionSecurity::Secure => (words.site_secure(), words.site_secure_hint()),
        ConnectionSecurity::Insecure => (words.site_insecure(), words.site_insecure_hint()),
        ConnectionSecurity::Broken => (words.site_broken(), words.site_broken_hint()),
        ConnectionSecurity::Local => (words.site_local(), words.site_local_hint()),
        ConnectionSecurity::Internal => (words.site_internal(), words.site_internal_hint()),
    };
    let (name, color) = connection::emblem(view, security);
    let color = if security == ConnectionSecurity::Secure {
        tokens.colors.success
    } else {
        color
    };
    block(view, name, color, title, hint)
}

/// A picture, a line that says it all, and a few words for who wants to know more.
fn block(
    view: &View<'_>,
    name: &'static str,
    color: Color,
    title: Written,
    hint: Written,
) -> Element {
    let tokens = view.tokens();
    let picto = icon(name).square(PICTO).color(color).decorative();
    let words = column()
        .fill_space()
        .child(lettering::body(tokens, title).weight(500))
        .child(lettering::muted(tokens, hint));
    row()
        .align(Align::Start)
        .gap(10.0)
        .padding(8.0)
        .radius(tokens.shapes.control_radius)
        .child(picto)
        .child(words)
}

/// The switch of the site, and what it did on this page.
fn protection(view: &View<'_>, site: &Site) -> Option<Element> {
    let host = without_www(site.host.as_deref()?).to_owned();
    let words = view.words;
    let settings = &view.state.settings;
    let excepted = settings.tracker_exceptions.iter().any(|exception| {
        let rest = host.strip_suffix(exception.as_str());
        rest.is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
    });
    let on = settings.block_trackers && !excepted;
    let page = view.state.page(site.tab);
    let blocked = page.map_or(0, |page| page.page.blocked_requests);
    let told = match (settings.block_trackers, excepted, blocked) {
        (false, ..) => words.site_protection_off_everywhere(),
        (_, true, _) => words.site_protection_off(),
        (.., 0) => words.site_nothing_blocked(),
        (.., 1) => words.site_blocked_one(),
        (.., many) => words.site_blocked(many),
    };
    let tokens = view.tokens();
    let color = if on {
        tokens.colors.success
    } else {
        tokens.colors.text_muted
    };
    let toggle = SiteCommand::SetProtection { host, on: !on };
    let toggle = switch(tokens, words.site_protection(), on, toggle.into())
        .disabled(!settings.block_trackers)
        .align_self(Align::Center);
    let block = block(view, "shield", color, words.site_protection(), told).fill_space();
    Some(row().padding_right(8.0).child(block).child(toggle))
}

fn actions(view: &View<'_>, site: &Site) -> Element {
    let words = view.words;
    let copy = TabCommand::CopyAddress(site.tab);
    let copy = action(view, "copy", words.site_copy_address(), copy.into());
    let is_site = site.host.is_some();
    let tweak = is_site.then(|| {
        let tweak = TweakCommand::Edit(site.tab);
        action(view, "brush", words.site_tweak(), tweak.into())
    });
    let origin = site.origin.clone().filter(|_| is_site);
    let clear = origin.map(|origin| {
        let clear = SiteCommand::ClearData(origin);
        action(view, "trash", words.site_clear_data(), clear.into())
    });
    column().child(copy).children(tweak).children(clear)
}

fn action(view: &View<'_>, name: &'static str, words: Written, command: Command) -> Element {
    let tokens = view.tokens();
    let colors = tokens.colors;
    row()
        .role(Role::Button)
        .height(32.0)
        .shrink(0.0)
        .gap(10.0)
        .padding_x(8.0)
        .radius(tokens.shapes.control_radius)
        .transition(motion::TOUCH)
        .when_hovered(|s| s.fill(colors.hover))
        .when_pressed(|s| s.fill(colors.pressed))
        .when_focus_visible(|s| s.border(2.0, colors.accent))
        .on_click(command)
        .child(
            icon(name)
                .square(PICTO)
                .color(colors.text_muted)
                .decorative(),
        )
        .child(lettering::body(tokens, words))
}
