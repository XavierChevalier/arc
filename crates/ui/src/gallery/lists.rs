//! Rows that scroll and that can be carried.

use super::Story;
use crate::controls::Tokens;
use crate::element::{Element, Rows, row, text, virtual_list};
use crate::input::{Input, PointerButton, WheelDelta};
use crate::style::{LayoutStyle, PaintStyle, TextStyle};
use accesskit::Role;

pub(super) fn stories() -> Vec<Story> {
    vec![
        Story::new("list-scrolled", 260.0, 220.0, history).posed(|stage| {
            stage.hover("Page 3");
            stage.input(Input::Wheel(WheelDelta::Pixels { x: 0.0, y: -470.0 }));
            // Resting on the scrollbar keeps it on screen.
            stage.move_pointer(240.0, 60.0);
        }),
        Story::new("row-carried", 260.0, 220.0, history).posed(|stage| {
            stage.hover("Page 2");
            stage.press_button(PointerButton::Primary);
            stage.move_pointer(140.0, 120.0);
            stage.move_pointer(145.0, 140.0);
        }),
    ]
}

/// A header every eight rows.
const GROUP: usize = 8;

fn history(tokens: &Tokens) -> Element<()> {
    let tokens = *tokens;
    let (colors, shapes) = (tokens.colors, tokens.shapes);
    let headers = (0..10).map(|group| group * GROUP);
    let rows = Rows::uniform(10 * GROUP, shapes.row_height).sticky(headers);
    let build = move |rank: usize| {
        let line = row().height(shapes.row_height).padding_x(10.0);
        if rank.is_multiple_of(GROUP) {
            let day = text(format!("Day {}", rank / GROUP + 1));
            return line
                .role(Role::Heading)
                .fill(colors.panel)
                .child(day.weight(600));
        }
        line.key(rank as u64)
            .role(Role::ListItem)
            .radius(9.0)
            .when_hovered(|s| s.fill(colors.hover))
            .when_dragged(|s| s.opacity(0.4))
            .on_click(())
            .draggable(rank)
            .child(text(format!("Page {rank}")))
    };
    virtual_list(rows, build)
        .role(Role::List)
        .label("History")
        .size(228.0, 188.0)
        .radius(shapes.panel_radius)
        .fill(colors.surface)
}
