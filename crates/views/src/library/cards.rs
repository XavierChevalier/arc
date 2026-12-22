//! Documents side by side, each with a picture of what it holds.

use super::days::time_of_day;
use super::parts::{self, INDENT};
use super::sections;
use crate::Element;
use crate::view::View;
use solstice_application::Command;
use solstice_application::internal_page::{InternalPage, LibrarySection};
use solstice_domain::geometry::Size;
use solstice_domain::library::{CivilDate, day_of};
use solstice_domain::time::Timestamp;
use solstice_ui::controls::{MenuItem, icon_button, menu};
use solstice_ui::prelude::*;

const GAP: f32 = 18.0;
const MIN_WIDTH: f32 = 200.0;

/// The size of the pictures: as many of them side by side as there is room for.
pub(super) fn picture_size(view: &View<'_>, section: LibrarySection) -> Size {
    let pane = parts::pane_width(view, InternalPage::Library(section));
    let is_narrow = pane < super::ROOM_FOR_NAMES;
    let names = if is_narrow {
        sections::NARROW
    } else {
        sections::WIDE
    };
    let room = (pane - names - 2.0 * parts::MARGIN).min(parts::MEASURE) - 2.0 * INDENT;
    let columns = ((room + GAP) / (MIN_WIDTH + GAP)).floor().max(1.0);
    let width = ((room - (columns - 1.0) * GAP) / columns).floor().max(1.0);
    Size::new(width, (width * 0.64).round())
}

pub(super) struct Card {
    pub key: u64,
    pub name: String,
    pub edited: String,
    /// What it holds, as large as [`picture_size`] says.
    pub content: Element,
    pub open: Command,
    pub actions: Vec<Action>,
}

/// An entry of the menu of a card.
#[derive(Clone)]
pub(super) struct Action {
    pub icon: &'static str,
    pub label: std::borrow::Cow<'static, str>,
    pub command: Command,
    /// Destroys the document.
    pub danger: bool,
}

/// When a document changed last, in a sentence.
pub(crate) fn edited(view: &View<'_>, at: Timestamp) -> String {
    let day = day_of(at, view.now, view.utc_offset_minutes);
    let this_year = CivilDate::at(view.now, view.utc_offset_minutes).year;
    view.words.edited(day, this_year, &time_of_day(view, at))
}

pub(super) fn grid(view: &View<'_>, size: Size, cards: Vec<Card>) -> Element {
    let cards = cards.into_iter().map(|card| element(view, size, card));
    let cards = row()
        .role(Role::List)
        .wrap()
        .gap(GAP)
        .align(Align::Start)
        .padding_x(INDENT)
        .children(cards);
    column().scroll_y().child(
        parts::measured(cards)
            .shrink(0.0)
            .padding_top(8.0)
            .padding_bottom(48.0),
    )
}

fn element(view: &View<'_>, size: Size, card: Card) -> Element {
    let tokens = view.tokens();
    let colors = tokens.colors;
    let sheet = row()
        .size(size.width, size.height)
        .shrink(0.0)
        .radius(tokens.shapes.panel_radius)
        .clip()
        .child(card.content);
    // Over the content, whose corners would otherwise cover it.
    let edge = row()
        .absolute()
        .top(0.0)
        .left(0.0)
        .size(size.width, size.height)
        .radius(tokens.shapes.panel_radius)
        .border(1.0, colors.separator)
        .transition(motion::TOUCH)
        .when_group_hovered(|s| s.border(1.5, colors.accent))
        .ignore_pointer();
    let about = column()
        .fill_space()
        .min_width(0.0)
        .child(
            parts::body(tokens, card.name.clone())
                .weight(500)
                .truncate(),
        )
        .child(parts::detail(tokens, card.edited.clone()).truncate());
    let open = column()
        .key("open")
        .role(Role::Button)
        .label(card.name.clone())
        .description(card.edited)
        .radius(tokens.shapes.panel_radius)
        .cursor(Cursor::Pointer)
        .transition(motion::TOUCH)
        .when_pressed(|s| s.scale(0.985))
        .on_click(card.open)
        .child(sheet)
        .child(edge)
        .child(
            row()
                .padding_x(4.0)
                .padding_top(8.0)
                .padding_right(34.0)
                .child(about),
        );
    column()
        .key(("card", card.key))
        .role(Role::ListItem)
        .hover_group()
        .width(size.width)
        .shrink(0.0)
        .glide(motion::ROWS)
        .presence(Presence::fade().scale(0.96), motion::ROWS)
        .child(parts::focus_ring(tokens, open))
        .child(more(view, &card.name, card.actions).top(size.height + 10.0))
}

fn more(view: &View<'_>, name: &str, actions: Vec<Action>) -> Element {
    let tokens = *view.tokens();
    let button = icon_button(&tokens, "dots", view.words.more_about(name))
        .key("more")
        .absolute()
        .right(0.0)
        .popup(move || {
            let items = actions.iter().cloned().map(|action| {
                let item = MenuItem::new(action.label, action.command).icon(action.icon);
                if action.danger { item.danger() } else { item }
            });
            menu(&tokens, items)
        });
    parts::on_demand(&tokens, button)
}
