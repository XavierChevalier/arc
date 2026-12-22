//! A folder, which may follow a feed.

use super::plan::{FolderLine, Line};
use super::shell::{indented, pick, surface, title};
use crate::Element;
use crate::sidebar::drag::DraggedItems;
use crate::sidebar::glyphs::glyph;
use crate::sidebar::kit::Kit;
use crate::sidebar::menus;
use crate::sidebar::parts::small_button;
use solstice_application::features::folders::{FeedStatus, FolderCommand};
use solstice_domain::ids::{FolderId, ItemId};
use solstice_domain::time::Timestamp;
use solstice_ui::controls::progress_ring;
use solstice_ui::prelude::*;
use solstice_ui::scene::{Command as Paint, Stroke};
use std::f32::consts::FRAC_PI_2;

/// How long something must be held over a closed folder before it opens.
const SPRING: f64 = 600.0;

pub(super) fn group(kit: &Kit, line: &Line, folder: &FolderLine, now: Timestamp) -> Element {
    let item = ItemId::from(folder.id);
    let colors = kit.tokens.colors;
    let live = folder.live.is_some();
    let menu = menus::of_folder(kit, folder.id, folder.icon.clone(), live);
    let toggle = FolderCommand::Toggle(folder.id);
    let go = pick(kit, item, toggle.clone().into());
    let state = folder.live.map(|status| checked(kit, status, now));
    let content = surface(kit, line, item, menu)
        .label(folder.name.clone())
        .when_some(state, Element::description)
        .expanded(folder.open)
        .when(!line.renaming, |row| {
            let towards = if folder.open {
                Key::ArrowLeft
            } else {
                Key::ArrowRight
            };
            row.on_click_with(go).on_key(towards, toggle.clone().into())
        })
        .child(picture(folder))
        .child(title(kit, line, item, &folder.name).weight(500))
        .when(!line.renaming, |row| {
            row.children(sign(kit, folder))
                .children(empty(kit, folder))
                .child(chevron(colors.text_muted, folder.open))
        });
    let row = indented(kit, line, content);
    if folder.open {
        return row;
    }
    row.on_carried_rest::<DraggedItems>(SPRING, toggle.into())
}

fn picture(folder: &FolderLine) -> Element {
    let name = match (&folder.icon, folder.live.is_some(), folder.open) {
        (Some(chosen), ..) => return glyph(chosen, 18.0),
        (None, true, _) => "rss",
        (None, false, true) => "folder-open",
        (None, false, false) => "folder",
    };
    icon(name).square(18.0).shrink(0.0).decorative()
}

/// Turns towards what comes out of the folder when it opens.
fn chevron(color: Color, open: bool) -> Element {
    const ARM: f32 = 3.2;
    let turned = if open { 1.0 } else { 0.0 };
    gauge(turned, motion::ROWS, move |turned, rect, scene| {
        let (sin, cos) = (turned * FRAC_PI_2).sin_cos();
        let [x, y] = rect.center();
        let point = |across: f32, down: f32| {
            let across = across - ARM / 2.0;
            [x + across * cos - down * sin, y + across * sin + down * cos]
        };
        scene.push(Paint::Stroke(Stroke {
            points: [point(0.0, -ARM), point(ARM, 0.0), point(0.0, ARM)].into(),
            width: 1.4,
            color,
        }));
    })
    .key("chevron")
    .square(14.0)
    .shrink(0.0)
    .margin_right(3.0)
    .decorative()
}

fn empty(kit: &Kit, folder: &FolderLine) -> Option<Element> {
    (folder.open && folder.len == 0 && folder.live.is_none()).then(|| {
        text(kit.words.sidebar_folder_empty())
            .font(11.0, 14.0)
            .color(kit.tokens.colors.text_muted)
            .single_line()
    })
}

/// A live folder says when it is reading its feed, and when it cannot.
fn sign(kit: &Kit, folder: &FolderLine) -> Option<Element> {
    let status = folder.live?;
    if status.refreshing {
        return Some(progress_ring(&kit.tokens, kit.words.feed_refreshing(), None).square(14.0));
    }
    status.problem.is_some().then(|| retry(kit, folder.id))
}

fn retry(kit: &Kit, folder: FolderId) -> Element {
    small_button(&kit.tokens, "warning", kit.words.feed_problem())
        .key("trouble")
        .skip_tab(true)
        .color(kit.tokens.colors.warning)
        .on_click(FolderCommand::RefreshFeed(folder).into())
}

fn checked(kit: &Kit, status: FeedStatus, now: Timestamp) -> std::borrow::Cow<'static, str> {
    let words = kit.words;
    match (status.refreshing, status.problem, status.refreshed_at) {
        (true, ..) => words.feed_refreshing(),
        (false, Some(_), _) => words.feed_problem(),
        (false, None, Some(at)) => words.feed_checked(&words.sidebar_ago(now.since(at))),
        (false, None, None) => words.feed_never(),
    }
}
