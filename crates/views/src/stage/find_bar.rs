//! Searching in the page, from the corner of its pane.

use super::lettering;
use crate::Element;
use crate::view::View;
use solstice_application::features::find::FindCommand;
use solstice_domain::ids::TabId;
use solstice_domain::page::FindState;
use solstice_ui::controls::{icon_button, panel};
use solstice_ui::motion::{self, Motion};
use solstice_ui::prelude::*;

const WIDTH: f32 = 330.0;
/// Until the page has answered to the first letter, nothing is found either: that must not flash.
const SOFTLY: Motion = Motion::Tween { millis: 450.0 };
const SHIFT: Modifiers = Modifiers {
    shift: true,
    ..Modifiers::NONE
};

pub(super) fn view(view: &View<'_>, tab: TabId) -> Option<Element> {
    let find = view.state.page(tab)?.page.find.as_ref()?;
    let words = view.words;
    let step = |icon, label, command: FindCommand| {
        icon_button(view.tokens(), icon, label)
            .on_click(command.into())
            .disabled(find.total == 0)
    };
    let close = icon_button(view.tokens(), "close", words.find_close());
    let away = Presence::fade().slide(0.0, -10.0).scale(0.98);
    let bar = panel(view.tokens())
        .key("find")
        .role(Role::Search)
        .label(words.find_in_page())
        .direction(Direction::Row)
        .align(Align::Center)
        .absolute()
        .top(10.0)
        .right(10.0)
        .width(WIDTH)
        .max_width(percent(94.0))
        .height(40.0)
        .gap(2.0)
        .padding_left(12.0)
        .padding_right(5.0)
        .transform_origin(1.0, 0.0)
        .presence(away, motion::PANELS)
        .on_escape(FindCommand::Close.into())
        .on_key(Key::Enter, FindCommand::Next.into())
        .on_key((SHIFT, Key::Enter), FindCommand::Previous.into())
        .child(field(view, find))
        .child(count(view, find))
        .child(step(
            "chevron-up",
            words.find_previous(),
            FindCommand::Previous,
        ))
        .child(step("chevron-down", words.find_next(), FindCommand::Next))
        .child(close.on_click(FindCommand::Close.into()));
    Some(bar)
}

fn field(view: &View<'_>, find: &FindState) -> Element {
    let colors = view.tokens().colors;
    let field = text_field(&find.query)
        .placeholder(view.words.find_in_page())
        .hint_color(colors.text_muted)
        .selection_color(colors.accent.alpha(0.35))
        .caret_color(colors.accent)
        .select_all_on_focus()
        .on_change(|text| FindCommand::SetQuery(text).into());
    field
        .element()
        .key("find-field")
        .label(view.words.find_in_page())
        .autofocus()
        .height(30.0)
        .min_width(40.0)
        .fill_space()
        .font(13.0, 18.0)
        .color(colors.text)
}

/// Said aloud, since the page moves without a word.
fn count(view: &View<'_>, find: &FindState) -> Element {
    let tokens = view.tokens();
    let words = if find.query.is_empty() {
        "".into()
    } else if find.found_nothing() {
        view.words.find_nothing()
    } else {
        view.words.find_count(find.current, find.total)
    };
    let shown = lettering::muted(tokens, words.clone())
        .single_line()
        .decorative();
    let shown = if find.found_nothing() {
        let shown = shown.color(tokens.colors.danger).key("nothing");
        shown.enter(Presence::fade(), SOFTLY)
    } else {
        shown.key("count")
    };
    row()
        .shrink(0.0)
        .padding_x(6.0)
        .role(Role::Status)
        .live()
        .label(words)
        .child(shown)
}
