//! The rows of a space.

mod day;
mod folder;
mod plan;
mod shell;
mod split;
mod tab;

pub(super) use tab::sound;

use super::drag::{Landing, receive};
use super::kit::Kit;
use crate::Element;
use crate::view::View;
use plan::{Line, LineKind, Plan};
use solstice_domain::geometry::Point as Spot;
use solstice_domain::workspace::Space;
use solstice_ui::prelude::*;
use std::rc::Rc;

/// Up to this many rows, they unfold and fold back one by one. Beyond, only those in sight are
/// built, and they merely slide.
const SHORT: usize = 80;

/// Everything rows need once the state is out of reach.
struct Sheet {
    kit: Kit,
    lines: Vec<Line>,
    landing: Landing,
    now: solstice_domain::time::Timestamp,
}

pub(super) fn view(view: &View<'_>, kit: &Kit, space: &Space, width: f32) -> Element {
    let Plan {
        lines,
        total,
        landing,
    } = Plan::of(view, space, width);
    let count = lines.len();
    let heights: Vec<f32> = lines.iter().map(|line| line.height).collect();
    let on_screen = lines.iter().position(Line::is_on_screen);
    let sheet = Rc::new(Sheet {
        kit: kit.clone(),
        lines,
        landing,
        now: view.now,
    });
    let list = if count > SHORT {
        virtual_list(Rows::known(heights).reveal(on_screen), {
            let sheet = sheet.clone();
            move |index| sheet.row(index)
        })
    } else {
        let folding = Presence::fade().collapse();
        let rows = (0..count).map(|index| {
            let row = sheet.row(index).shrink(0.0);
            row.presence(folding, motion::ROWS)
                .revealed(Some(index) == on_screen)
        });
        column()
            .scroll_y()
            .children(rows)
            .child(blank(&sheet, total))
    };
    list.key(crate::ROWS_KEY)
        .role(Role::Tree)
        .label(view.words.sidebar_rows_of(&space.name))
        .arrow_keys(ArrowKeys::VERTICAL)
        .fill_space()
}

/// What is left under the last row also receives what is dropped.
fn blank(sheet: &Sheet, top: f32) -> Element {
    let colors = sheet.kit.tokens.colors;
    let element = column().key("blank").min_height(12.0).grow(1.0);
    receive(element, &sheet.landing, Spot::new(0.0, -top), colors.accent)
}

impl Sheet {
    fn row(&self, index: usize) -> Element {
        let Some(line) = self.lines.get(index) else {
            return row();
        };
        let element = match &line.kind {
            LineKind::Tab(face) => tab::alone(&self.kit, line, face),
            LineKind::Split(split) => split::side_by_side(&self.kit, line, split),
            LineKind::Folder(folder) => folder::group(&self.kit, line, folder, self.now),
            LineKind::Day { busy } => day::separator(&self.kit, *busy),
            LineKind::NewTab => day::new_tab(&self.kit),
        };
        let accent = self.kit.tokens.colors.accent;
        receive(element, &self.landing, Spot::new(0.0, -line.top), accent)
            .key(line.key())
            .height(line.height)
            .glide(motion::ROWS)
    }
}
