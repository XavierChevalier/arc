//! Lists cut into days, the latest first.

use super::parts;
use crate::Element;
use crate::view::View;
use solstice_domain::library::{CivilDate, DayLabel, day_of};
use solstice_domain::time::{DAY, MINUTE, Timestamp};
use solstice_ui::prelude::*;

const HEADING_HEIGHT: f32 = 40.0;
const END_HEIGHT: f32 = 48.0;

/// A line of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Line<T> {
    Day(DayLabel),
    Item(T),
}

/// Puts a heading above the items of each day. They come in order, the latest first.
pub(super) fn by_day<T>(
    view: &View<'_>,
    items: impl IntoIterator<Item = (Timestamp, T)>,
) -> Vec<Line<T>> {
    let mut lines = Vec::new();
    let mut current = None;
    for (at, item) in items {
        let day = day_of(at, view.now, view.utc_offset_minutes);
        if current.replace(day) != Some(day) {
            lines.push(Line::Day(day));
        }
        lines.push(Line::Item(item));
    }
    lines
}

/// The list itself. `end` closes it: some air, or the sign that the rest is coming.
pub(super) fn list<T: 'static>(
    view: &View<'_>,
    lines: Vec<Line<T>>,
    height: impl Fn(&T) -> f32,
    item: impl Fn(&T) -> Element + 'static,
    end: impl Fn() -> Element + 'static,
) -> Element {
    let heights = lines.iter().map(|line| match line {
        Line::Day(_) => HEADING_HEIGHT,
        Line::Item(item) => height(item),
    });
    let headings = lines
        .iter()
        .enumerate()
        .filter_map(|(rank, line)| matches!(line, Line::Day(_)).then_some(rank));
    let rows = Rows::known(heights.chain([END_HEIGHT])).sticky(headings);
    let (tokens, words) = (*view.tokens(), view.words);
    let this_year = CivilDate::at(view.now, view.utc_offset_minutes).year;
    virtual_list(rows, move |rank| match lines.get(rank) {
        Some(Line::Day(day)) => {
            let words = parts::heading(&tokens, words.day(*day, this_year));
            // Opaque: the rows go under it.
            parts::measured(words.padding_left(parts::INDENT))
                .height(HEADING_HEIGHT)
                .padding_bottom(6.0)
                .align(Align::End)
                .fill(tokens.colors.panel)
        }
        Some(Line::Item(line)) => parts::measured(item(line)),
        None => parts::measured(end()).height(END_HEIGHT),
    })
    .key("list")
    .role(Role::List)
}

/// "14:32", for a clock on the wall.
pub(super) fn time_of_day(view: &View<'_>, at: Timestamp) -> String {
    let local = at.plus(i64::from(view.utc_offset_minutes) * MINUTE).0;
    let minutes = local.rem_euclid(DAY) / MINUTE;
    format!("{}:{:02}", minutes / 60, minutes % 60)
}
