//! The card when no tab is open: the sun rests on the horizon, and the command bar is one key away.

use super::{drop, frames, lettering};
use crate::Element;
use crate::look::opaque;
use crate::view::View;
use solstice_application::features::command_bar::CommandBarCommand;
use solstice_application::state::WindowKind;
use solstice_domain::omnibox::CommandBarMode;
use solstice_domain::shortcuts::ids;
use solstice_domain::theme::brand;
use solstice_ui::controls::shortcut_hint;
use solstice_ui::motion;
use solstice_ui::prelude::*;

pub(super) fn view(view: &View<'_>) -> Element {
    let words = view.words;
    let tokens = view.tokens();
    let is_mini = view.window.kind == WindowKind::Mini;
    let (title, hint) = if is_mini {
        (words.clear_sky_mini(), None)
    } else {
        (words.clear_sky(), Some(words.clear_sky_hint()))
    };
    let title = text(title)
        .font(19.0, 26.0)
        .weight(600)
        .color(tokens.colors.text)
        .heading(1);
    let hint = hint.map(|hint| lettering::muted(tokens, hint).text_align(TextAlign::Center));
    // The card takes the place of a page at once; what is on it comes softly.
    let sheet = column()
        .key("clear-sky")
        .max_width(percent(100.0))
        .align(Align::Center)
        .gap(4.0)
        .child(horizon(view).margin_bottom(22.0))
        .child(title)
        .children(hint)
        .child(invitation(view).margin_top(18.0))
        .glide(motion::SIDEBAR)
        .enter(Presence::fade().with_parent(), motion::PANELS);
    let card = column()
        .key(crate::VACANT_KEY)
        .centered()
        .padding(24.0)
        .radius(view.layout.card_radius)
        .fill(tokens.colors.surface)
        .glide(motion::SIDEBAR)
        .child(super::surroundings(view))
        .child(sheet);
    frames::placed(drop::accepts_rows(view, card), view.layout.card)
}

/// The mark of the browser: a disc over the longest and the shortest day.
fn horizon(view: &View<'_>) -> Element {
    let colors = view.tokens().colors;
    let day = |width: f32, ink: f32| {
        let bar = row().size(width, 6.0).radius(3.0);
        bar.fill(colors.text.alpha(ink))
    };
    let [dawn, ember] = [brand::DAWN, brand::EMBER].map(opaque);
    let sun = row()
        .square(44.0)
        .radius(22.0)
        .fill(linear_gradient(180.0, [(0.0, dawn), (1.0, ember)]))
        .shadow(Shadow {
            color: ember.alpha(0.55),
            blur: 48.0,
            spread: 2.0,
            offset: [0.0, 0.0],
        });
    column()
        .align(Align::Center)
        .gap(9.0)
        .decorative()
        .child(sun)
        .child(day(92.0, 0.22))
        .child(day(48.0, 0.14))
}

/// Looks like the place to type, and opens it.
fn invitation(view: &View<'_>) -> Element {
    let tokens = view.tokens();
    let colors = tokens.colors;
    let shortcuts = view.state.keymap.shortcuts_of(ids::NEW_TAB);
    let platform = view.state.environment.platform;
    let keys = shortcuts
        .first()
        .map(|keys| view.words.keys(*keys, platform));
    row()
        .role(Role::Button)
        .label(view.words.page_no_address())
        .height(38.0)
        .width(320.0)
        .max_width(percent(100.0))
        .padding_left(12.0)
        .padding_right(10.0)
        .gap(9.0)
        .radius(11.0)
        .fill(colors.panel)
        .border(1.0, colors.separator)
        .shadow(Shadow {
            color: colors.shadow,
            blur: 14.0,
            spread: -2.0,
            offset: [0.0, 4.0],
        })
        .cursor(Cursor::Text)
        .transition(motion::TOUCH)
        .when_hovered(|s| s.border(1.0, colors.text_muted))
        .when_pressed(|s| s.scale(0.985))
        .when_focus_visible(|s| s.border(2.0, colors.accent))
        .on_click(CommandBarCommand::Open(CommandBarMode::NewTab).into())
        .child(icon("search").square(17.0).color(colors.text_muted))
        .child(
            lettering::muted(tokens, view.words.page_no_address())
                .truncate()
                .fill_space(),
        )
        .children(keys.map(|keys| shortcut_hint(tokens, keys)))
}
