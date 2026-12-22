//! The veil over the page, and the area cut out of it.

use super::{cancel, divider, over_page, strip};
use crate::Element;
use crate::boards::{cursor_of, knob};
use crate::view::View;
use solstice_application::Command;
use solstice_application::features::boards::PointerPhase;
use solstice_application::features::capture::{CaptureCommand, CapturePointer, Selection};
use solstice_domain::canvas::Handle;
use solstice_domain::geometry::{Point as Spot, Rect as Area};
use solstice_domain::ids::TabId;
use solstice_ui::controls::{ButtonLook, button, with_icon};
use solstice_ui::prelude::*;

/// How dark the page gets, whatever the colours of the window.
const VEIL: f32 = 0.5;

pub(super) fn view(view: &View<'_>, tab: TabId, selection: Selection, page: Area) -> Element {
    let area = selection.area.map(on_pixels);
    let zoom = view.state.page(tab).map_or(1.0, |tab| tab.page.zoom as f32);
    let mut sheet = row()
        .key("sheet")
        .role(Role::Canvas)
        .label(view.words.capture_page())
        .description(view.words.capture_hint())
        // The whole window: a gesture may begin beside the page to reach its edge.
        .absolute()
        .left(-page.x)
        .top(-page.y)
        .size(view.window.size.width, view.window.size.height)
        .cursor(Cursor::Crosshair)
        .focusable()
        .autofocus()
        .child(veil(view, page, area));
    if let Some(area) = area {
        sheet = sheet.children(frame(view, area));
        sheet = sheet.child(size(view, area, page, zoom));
    }
    let is_held = selection.grip.is_some();
    // What is chosen would be hidden by the buttons meanwhile.
    let actions = (!is_held).then(|| actions(view, area.is_some()));
    let hint = (area.is_none() && !is_held).then(|| hint(view));
    over_page(page)
        .child(keys(listen(sheet)))
        .children(hint)
        .children(actions)
}

fn on_pixels(area: Area) -> Area {
    Area::spanning(
        Spot::new(area.x.round(), area.y.round()),
        Spot::new(area.right().round(), area.bottom().round()),
    )
}

fn listen(sheet: Element) -> Element {
    let send = |phase, at: Point| -> Command {
        let position = Spot::new(at.x, at.y);
        CaptureCommand::Pointer(CapturePointer { phase, position }).into()
    };
    sheet
        .on_press_with(move |click: Click| send(PointerPhase::Down, click.position))
        .on_click_with(move |click: Click| send(PointerPhase::Up, click.position))
        .on_double_click(CaptureCommand::Take.into())
        .on_drag(move |drag: Drag| {
            let phase = match drag.phase {
                DragPhase::Start | DragPhase::Move => PointerPhase::Move,
                DragPhase::End => PointerPhase::Up,
                DragPhase::Cancel => PointerPhase::Cancel,
            };
            send(phase, drag.position)
        })
}

/// Arrows move the area, with Shift they stretch it, as they do with a text. With Alt, by a pixel.
fn keys(sheet: Element) -> Element {
    const STEP: f32 = 10.0;
    let arrows = [
        (Key::ArrowLeft, -1.0, 0.0),
        (Key::ArrowRight, 1.0, 0.0),
        (Key::ArrowUp, 0.0, -1.0),
        (Key::ArrowDown, 0.0, 1.0),
    ];
    let sheet = sheet.on_key(Key::Enter, CaptureCommand::Take.into());
    arrows.into_iter().fold(sheet, |sheet, (key, x, y)| {
        [(Modifiers::NONE, STEP), (Modifiers::ALT, 1.0)]
            .into_iter()
            .fold(sheet, |sheet, (held, step)| {
                let by = Spot::new(x * step, y * step);
                let stretching = Modifiers {
                    shift: true,
                    ..held
                };
                sheet
                    .on_key((held, key.clone()), CaptureCommand::Nudge(by).into())
                    .on_key(
                        (stretching, key.clone()),
                        CaptureCommand::Stretch(by).into(),
                    )
            })
    })
}

/// Four pieces around the area, or a single one.
fn veil(view: &View<'_>, page: Area, area: Option<Area>) -> Element {
    let ink = Color {
        a: VEIL,
        ..view.tokens().colors.scrim
    };
    let whole = Area::new(0.0, 0.0, page.width, page.height);
    let pieces = area.map_or_else(
        || vec![whole],
        |area| {
            let hole = area.translated(Spot::new(-page.x, -page.y));
            let below = whole.height - hole.bottom();
            let beside = whole.width - hole.right();
            vec![
                Area::new(0.0, 0.0, whole.width, hole.y),
                Area::new(0.0, hole.bottom(), whole.width, below),
                Area::new(0.0, hole.y, hole.x, hole.height),
                Area::new(hole.right(), hole.y, beside, hole.height),
            ]
        },
    );
    placed(row(), page)
        .radius(view.layout.card_radius)
        .clip()
        .ignore_pointer()
        .children(
            pieces
                .into_iter()
                .map(|piece| placed(row(), piece).fill(ink)),
        )
}

fn placed(element: Element, place: Area) -> Element {
    element
        .absolute()
        .left(place.x)
        .top(place.y)
        .size(place.width.max(0.0), place.height.max(0.0))
}

/// The line around the area, and what is pulled to change it.
fn frame(view: &View<'_>, area: Area) -> Vec<Element> {
    let accent = view.tokens().colors.accent;
    let line = placed(row(), area.inset(-1.0))
        .key("area")
        .border(1.5, accent)
        .cursor(Cursor::Move);
    let handles = Handle::ALL.map(|handle| {
        knob(handle.position(area), accent)
            .key(("handle", handle as u64))
            .radius(3.5)
            .cursor(cursor_of(handle))
    });
    [line].into_iter().chain(handles).collect()
}

/// In pixels of the page, over the corner of the area where there is room.
fn size(view: &View<'_>, area: Area, page: Area, zoom: f32) -> Element {
    const HEIGHT: f32 = 22.0;
    const GAP: f32 = 10.0;
    let colors = view.tokens().colors;
    let zoom = if zoom > 0.0 { zoom } else { 1.0 };
    let pixels = |length: f32| (length / zoom).round() as u32;
    let label = format!("{} × {}", pixels(area.width), pixels(area.height));
    let above = area.y - page.y >= HEIGHT + 2.0 * GAP;
    let (left, top) = if above {
        (area.x, area.y - HEIGHT - GAP)
    } else {
        (area.x + GAP, area.y + GAP)
    };
    row()
        .key("size")
        .absolute()
        .left(left)
        .top(top)
        .height(HEIGHT)
        .padding_x(7.0)
        .radius(6.0)
        .fill(colors.panel)
        .ignore_pointer()
        .child(
            text(label)
                .font(12.0, 16.0)
                .weight(500)
                .single_line()
                .color(colors.text),
        )
}

fn hint(view: &View<'_>) -> Element {
    let colors = view.tokens().colors;
    let words = column()
        .child(text(view.words.capture_page()).weight(600))
        .child(text(view.words.capture_hint()).color(colors.text_muted));
    let card = strip(view)
        .shrink(1.0)
        .gap(12.0)
        .padding_x(16.0)
        .padding_y(12.0)
        .max_width(480.0)
        .child(
            icon("crop")
                .square(22.0)
                .shrink(0.0)
                .color(colors.accent)
                .decorative(),
        )
        .child(words.shrink(1.0).min_width(0.0));
    row()
        .key("hint")
        .absolute()
        .inset(0.0)
        .centered()
        .padding(24.0)
        .ignore_pointer()
        .child(card)
        .presence(Presence::fade().scale(0.97), motion::FADE)
}

fn actions(view: &View<'_>, has_area: bool) -> Element {
    let (tokens, words) = (view.tokens(), view.words);
    let main = |is_main| {
        if is_main {
            ButtonLook::Primary
        } else {
            ButtonLook::Quiet
        }
    };
    let action = |key, glyph, label, look, command: CaptureCommand| {
        with_icon(tokens, button(tokens, look, label), glyph)
            .key(key)
            .on_click(command.into())
    };
    let area = has_area.then(|| {
        let label = words.capture_area();
        action("take", "crop", label, main(true), CaptureCommand::Take)
            .presence(Presence::fade().scale(0.9), motion::ROWS)
    });
    strip(view)
        .key("actions")
        .children(area)
        .child(action(
            "visible",
            "screen",
            words.capture_visible(),
            main(!has_area),
            CaptureCommand::TakeVisible,
        ))
        .child(action(
            "whole",
            "file",
            words.capture_whole_page(),
            main(false),
            CaptureCommand::TakeFullPage,
        ))
        .child(divider(view))
        .child(cancel(view))
        .presence(Presence::fade().slide(0.0, 10.0), motion::PANELS)
}
