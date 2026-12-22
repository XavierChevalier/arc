use super::Scroll;
use crate::element::{Element, ElementId, List, Rows};
use crate::geometry::Point;
use crate::memory::Memory;
use crate::motion::Motion;
use crate::style::LayoutStyle;
use crate::time::Time;
use crate::tree::Node;
use std::ops::Range;

/// What a list shows, according to the last frame: at most a whole window.
fn seen(scroll: Option<&Scroll>, rows: &Rows, window: f32, now: Time) -> Range<f32> {
    let known = scroll.filter(|scroll| scroll.known);
    let height = known.map_or(window, |scroll| scroll.port.height);
    let top = known.map_or(0.0, |scroll| scroll.position(now).y);
    let top = top.min(rows.total() - height).max(0.0);
    top..top + height
}

/// The children of a virtual list: the rows on screen, the sticky row above them, and an invisible
/// one that gives the content its height.
pub(in crate::ui) fn rows_to_build<M>(
    id: ElementId,
    list: &mut List<M>,
    memory: &Memory,
    window: f32,
    now: Time,
) -> Vec<Element<M>> {
    let List { rows, build, built } = list;
    let extent = crate::element::row()
        .key("extent")
        .height(rows.total())
        .shrink(0.0);
    let mut children = vec![extent.ignore_pointer()];
    let range = rows.within(&seen(memory.get::<Scroll>(id), rows, window, now));
    *built = range.clone();
    let header = rows
        .header_above(range.start)
        .filter(|header| *header < range.start);
    let place = |row: usize| {
        let span = rows.span(row);
        let element = build(row).position(row + 1, rows.len());
        let element = element
            .absolute()
            .top(span.start)
            .left(0.0)
            .right(0.0)
            .height(span.end - span.start);
        let element = if rows.sticky.contains(&row) {
            element.sticky()
        } else {
            element
        };
        if element.key.is_some() {
            element
        } else {
            element.key(("row", row as u64))
        }
    };
    children.extend(header.into_iter().chain(range).map(place));
    children
}

/// Whether the rows built before the layout do not fill the list after it.
pub(in crate::ui) fn is_short<M>(node: &Node<M>, scroll: &Scroll) -> bool {
    let Some(list) = &node.list else {
        return false;
    };
    let top = node.scroll.y;
    let seen = top..(top + scroll.port.height).min(list.rows.total());
    let built = list.built.clone();
    list.rows.top(built.start) > seen.start || list.rows.top(built.end) < seen.end
}

pub(super) fn reveal_row(scroll: &mut Scroll, rows: &Rows, motion: Motion, now: Time) {
    if scroll.revealed_row == rows.revealed {
        return;
    }
    scroll.revealed_row = rows.revealed;
    let Some(row) = rows.revealed.filter(|row| *row < rows.len()) else {
        return;
    };
    let header = rows.header_above(row).filter(|header| *header != row);
    let covered = header.map_or(0.0, |header| {
        let span = rows.span(header);
        span.end - span.start
    });
    let goal = scroll.goal();
    let y = super::reveal::closest(goal.y, scroll.port.height, &rows.span(row), covered);
    scroll.move_to(Point::new(goal.x, y), motion, now);
}
