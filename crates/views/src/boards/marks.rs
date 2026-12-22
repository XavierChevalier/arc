//! What shows over the shapes while they are chosen, moved and aligned.

use super::Canvas;
use super::canvas::cursor_of;
use super::paint::{self, Place};
use super::shapes::over;
use crate::Element;
use crate::view::View;
use solstice_application::features::boards::{BoardSession, Gesture, Grips};
use solstice_domain::canvas::{Guide, Viewport};
use solstice_domain::geometry::{Point as Spot, Rect as Area};
use solstice_ui::prelude::*;

const HANDLE: f32 = 11.0;

/// They are parts of the canvas: a press on a handle is one on the canvas, which knows better.
pub(super) fn view(view: &View<'_>, canvas: Canvas<'_>) -> Vec<Element> {
    let (session, accent) = (canvas.session, view.tokens().colors.accent);
    let viewport = session.viewport;
    let mut marks = Vec::new();
    // Handles would hide what is being placed.
    let is_moving = matches!(session.gesture, Some(Gesture::Moving { .. }));
    match session.grips().filter(|_| !is_moving) {
        Some(Grips::Frame { frame, handles }) => {
            marks.extend(outlines(session, accent));
            marks.push(outline(frame, viewport, accent).cursor(Cursor::Move));
            marks.extend(handles.into_iter().map(|handle| {
                self::handle(handle.position(frame), viewport, accent)
                    .key(("handle", handle as u64))
                    .radius(3.5)
                    .cursor(cursor_of(handle))
            }));
        }
        Some(Grips::Ends { tail, head }) => {
            marks.extend([("tail", tail), ("head", head)].map(|(name, end)| {
                handle(end, viewport, accent)
                    .key(name)
                    .radius(HANDLE / 2.0)
                    .cursor(Cursor::Crosshair)
            }));
        }
        None => {}
    }
    if let Some(gesture) = &session.gesture {
        marks.extend(guides(
            gesture.guides(),
            viewport,
            view.tokens().colors.danger,
        ));
        if let Gesture::Selecting { area, .. } = gesture {
            marks.push(marquee(*area, viewport, accent));
        }
    }
    marks
}

/// Around each shape, when several are chosen.
fn outlines(session: &BoardSession, accent: Color) -> Vec<Element> {
    if session.selection.len() < 2 {
        return Vec::new();
    }
    let shapes = session.selected_shapes();
    shapes
        .map(|shape| outline(shape.frame(), session.viewport, accent.alpha(0.4)))
        .collect()
}

fn outline(frame: Area, viewport: Viewport, color: Color) -> Element {
    /// Between a shape and the line around it, in pixels.
    const AIR: f32 = 1.0;
    let frame = frame.inset(-AIR / viewport.zoom);
    over(row(), frame, viewport).radius(2.0).border(1.5, color)
}

fn handle(at: Spot, viewport: Viewport, accent: Color) -> Element {
    knob(viewport.to_screen(at), accent)
}

/// What is pulled to change a frame, around a point of the parent.
pub(crate) fn knob(at: Spot, accent: Color) -> Element {
    row()
        .absolute()
        .left(at.x - HANDLE / 2.0)
        .top(at.y - HANDLE / 2.0)
        .square(HANDLE)
        .fill(Color::WHITE)
        .border(2.0, accent)
        .transition_of([Property::Scale], motion::TOUCH)
        .when_hovered(|s| s.scale(1.25))
}

fn marquee(area: Area, viewport: Viewport, accent: Color) -> Element {
    over(row(), area, viewport)
        .radius(2.0)
        .fill(accent.alpha(0.12))
        .border(1.0, accent)
        .ignore_pointer()
}

/// The lines along which things are aligned, past their ends so that they are seen.
fn guides(guides: &[Guide], viewport: Viewport, color: Color) -> Option<Element> {
    const PAST: f32 = 8.0;
    let guides = guides.to_vec();
    (!guides.is_empty()).then(|| {
        custom(move |area, scene| {
            let place = Place::new(viewport, area);
            for guide in &guides {
                let (from, to) = (place.point(guide.from), place.point(guide.to));
                let past = if from[0].to_bits() == to[0].to_bits() {
                    [0.0, PAST]
                } else {
                    [PAST, 0.0]
                };
                let line = vec![
                    [from[0] - past[0], from[1] - past[1]],
                    [to[0] + past[0], to[1] + past[1]],
                ];
                paint::line(line, 1.0, color, scene);
            }
        })
        .key("guides")
        .absolute()
        .inset(0.0)
        .ignore_pointer()
    })
}
