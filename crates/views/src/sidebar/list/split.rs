//! Tabs side by side, which share a row.

use super::plan::{Line, SplitLine};
use super::shell::{indented, pick, surface, title};
use super::tab::sound;
use crate::Element;
use crate::sidebar::face::Face;
use crate::sidebar::kit::Kit;
use crate::sidebar::menus;
use crate::sidebar::parts::{on_approach, small_button};
use solstice_application::Command;
use solstice_application::features::tabs::TabCommand;
use solstice_domain::ids::ItemId;
use solstice_ui::prelude::*;

pub(super) fn side_by_side(kit: &Kit, line: &Line, split: &SplitLine) -> Element {
    let item = ItemId::from(split.id);
    let words = kit.words;
    let menu = menus::of_split(kit, split.id, split.axis, &split.panes, line.section);
    let label = match (&split.name, split.panes.first()) {
        (Some(name), _) => name.clone(),
        (None, Some(first)) => words
            .sidebar_split_of(&first.title, split.panes.len() - 1)
            .into_owned(),
        (None, None) => String::new(),
    };
    let close = small_button(&kit.tokens, "close", words.sidebar_close())
        .skip_tab(true)
        .on_click(TabCommand::Close(item).into());
    let go = pick(kit, item, TabCommand::Activate(item).into());
    let content = surface(kit, line, item, menu)
        .label(label)
        .padding_left(4.0)
        .gap(0.0)
        .when(!line.renaming, |row| row.on_click_with(go))
        .on_middle_click(TabCommand::Close(item).into());
    let content = if line.renaming || split.name.is_some() {
        named(kit, line, split, content)
    } else {
        let cells = split.panes.iter().enumerate();
        content.children(cells.map(|(rank, face)| cell(kit, split, face, rank)))
    };
    indented(kit, line, content.child(on_approach(close).key("close")))
}

/// Under the name the user gave it, a split shows only the pictures of its panes.
fn named(kit: &Kit, line: &Line, split: &SplitLine, content: Element) -> Element {
    let pictures = split.panes.iter().map(|face| {
        face.picture(&kit.tokens, 16.0)
            .key(("picture", face.tab.0))
            .margin_left(-4.0)
    });
    let name = split.name.clone().unwrap_or_default();
    content
        .gap(8.0)
        .child(row().padding_left(9.0).children(pictures))
        .child(title(kit, line, split.id.into(), &name))
}

/// Between two panes.
fn seam(color: Color) -> Element {
    column()
        .absolute()
        .left(-3.0)
        .top(5.0)
        .bottom(5.0)
        .width(1.0)
        .fill(color)
        .ignore_pointer()
}

/// A pane, which a click brings to the front with its neighbours.
fn cell(kit: &Kit, split: &SplitLine, face: &Face, rank: usize) -> Element {
    let colors = kit.tokens.colors;
    let focused = face.shown && split.focused == Some(face.tab);
    let go = pick(
        kit,
        split.id.into(),
        Command::from(TabCommand::Activate(face.item())),
    );
    let quiet = !face.loaded || (face.shown && !focused);
    // Three panes or more leave no room for words.
    let roomy = split.panes.len() < 3;
    row()
        .key(("pane", face.tab.0))
        .height(26.0)
        .basis(0.0)
        .grow(1.0)
        .min_width(0.0)
        .padding_x(5.0)
        .gap(6.0)
        .radius(7.0)
        .role(Role::Button)
        .label(face.title.clone())
        .tooltip(face.title.clone())
        .selected(focused)
        .skip_tab(true)
        .when(rank > 0, |cell| {
            cell.margin_left(5.0).child(seam(colors.separator))
        })
        .color(if quiet {
            colors.text_muted
        } else {
            colors.text
        })
        .transition(motion::TOUCH)
        .when(focused, |cell| cell.fill(colors.hover))
        .when_hovered(|s| s.fill(colors.hover))
        .on_click_with(go)
        .child(face.picture(&kit.tokens, 16.0))
        .child(
            text(face.title.clone())
                .font(if roomy { 13.0 } else { 12.0 }, 18.0)
                .truncate()
                .fill_space(),
        )
        .children(sound(kit, face))
}
