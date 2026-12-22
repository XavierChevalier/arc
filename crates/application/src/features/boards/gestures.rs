//! What the pointer does, depending on the tool and on what is under it.

use super::session::{ArrowEnd, BoardSession, Gesture, Grips, Pen};
use super::{BoardPointer, PointerPhase, Tool};
use solstice_domain::canvas::{
    Edit, Guide, Handle, Shape, ShapeId, ShapeKind, SnappedMove, snap_move, snap_resize,
};
use solstice_domain::geometry::{Point, Rect, Size};
use solstice_domain::time::Timestamp;
use std::collections::BTreeSet;

// In pixels of the screen, whatever the zoom.
/// How far from a handle it can still be caught.
const GRIP: f32 = 10.0;
/// How far from a thin line it can still be caught.
const HIT: f32 = 6.0;
/// How close edges come before they align.
const SNAP: f32 = 6.0;
/// Below this, a drag was meant as a click.
const CLICK: f32 = 4.0;
/// How much a stroke may be simplified.
const SMOOTHING: f32 = 0.6;

/// What a click makes, on the board.
const USUAL_SHAPE: Size = Size::new(160.0, 100.0);

impl BoardSession {
    pub(super) fn point(&mut self, pointer: BoardPointer, now: Timestamp) {
        let at = self.viewport.to_board(pointer.position);
        match pointer.phase {
            PointerPhase::Down => {
                // In case the window missed the end of the previous gesture.
                self.release(now);
                self.pressed = at;
                self.press(pointer, at, now);
            }
            PointerPhase::Move => self.drag(pointer, at, now),
            PointerPhase::Up => {
                self.release(now);
                if pointer.double_click {
                    self.double_click(now);
                }
            }
            PointerPhase::Cancel => self.interrupt(),
        }
    }

    fn press(&mut self, pointer: BoardPointer, at: Point, now: Timestamp) {
        self.stop_writing(now);
        self.gesture = match self.tool {
            Tool::Hand => Some(Gesture::Panning {
                last: pointer.position,
            }),
            Tool::Pen => Some(Gesture::Drawing { points: vec![at] }),
            Tool::Rectangle | Tool::Ellipse | Tool::Arrow => {
                Some(Gesture::Shaping { from: at, to: at })
            }
            Tool::Text => {
                self.write_at(at);
                None
            }
            Tool::Select => self.hold(at, pointer.constrain),
        };
        if matches!(
            self.gesture,
            Some(Gesture::Moving { .. } | Gesture::Resizing { .. } | Gesture::Aiming { .. })
        ) {
            self.editor.begin_group();
        }
    }

    /// Takes a grip of the selection, a shape, or starts a marquee on the bare board.
    fn hold(&mut self, at: Point, constrain: bool) -> Option<Gesture> {
        if let Some(gesture) = self.hold_grip(at) {
            return Some(gesture);
        }
        let Some(shape) = self.under(at) else {
            let kept = if constrain {
                self.selection.clone()
            } else {
                BTreeSet::default()
            };
            self.selection.clone_from(&kept);
            let area = Rect::spanning(at, at);
            return Some(Gesture::Selecting {
                from: at,
                area,
                kept,
            });
        };
        if constrain && self.selection.remove(&shape) {
            return None;
        }
        let clicked = (!constrain && self.selection.contains(&shape)).then_some(shape);
        if !constrain && clicked.is_none() {
            self.selection.clear();
        }
        self.selection.insert(shape);
        Some(Gesture::Moving {
            grab: at,
            from: self.board().frame_of(&self.selected_ids())?,
            clicked,
            guides: Vec::new(),
        })
    }

    fn hold_grip(&self, at: Point) -> Option<Gesture> {
        let reach = GRIP / self.viewport.zoom;
        match self.grips()? {
            Grips::Ends { tail, head } => {
                let end = if head.distance(at) <= tail.distance(at) {
                    (ArrowEnd::Head, head)
                } else {
                    (ArrowEnd::Tail, tail)
                };
                let arrow = *self.selection.first()?;
                (end.1.distance(at) <= reach).then_some(Gesture::Aiming { arrow, end: end.0 })
            }
            Grips::Frame { frame, handles } => {
                let handle = Handle::at(frame, at, reach).filter(|h| handles.contains(h))?;
                Some(Gesture::Resizing {
                    handle,
                    grab: at,
                    from: frame,
                    guides: Vec::new(),
                })
            }
        }
    }

    fn under(&self, at: Point) -> Option<ShapeId> {
        self.board().shape_at(at, HIT / self.viewport.zoom)
    }

    fn drag(&mut self, pointer: BoardPointer, at: Point, now: Timestamp) {
        let constrain = pointer.constrain;
        let Some(mut gesture) = self.gesture.take() else {
            return;
        };
        match &mut gesture {
            Gesture::Panning { last } => {
                let by = between(*last, pointer.position);
                self.viewport = self.viewport.panned(by);
                *last = pointer.position;
            }
            Gesture::Selecting { from, area, kept } => {
                *area = Rect::spanning(*from, at);
                self.selection = self.board().shapes_in(*area).into_iter().collect();
                self.selection.extend(kept.iter());
            }
            Gesture::Moving {
                grab, from, guides, ..
            } => {
                let snapped = self.move_to(*from, between(*grab, at), constrain, now);
                *guides = snapped.guides;
            }
            Gesture::Resizing {
                handle,
                grab,
                from,
                guides,
            } => {
                let by = between(*grab, at);
                *guides = self.resize_to(*handle, *from, by, constrain, now);
            }
            Gesture::Aiming { arrow, end } => self.aim(*arrow, *end, at, constrain, now),
            Gesture::Drawing { points } => {
                if constrain {
                    points.truncate(1);
                }
                points.push(at);
            }
            Gesture::Shaping { from, to } => *to = self.stretched(*from, at, constrain),
        }
        self.gesture = Some(gesture);
    }

    /// Shift keeps the movement on one axis.
    fn move_to(&mut self, from: Rect, by: Point, straight: bool, now: Timestamp) -> SnappedMove {
        let by = match (straight, by.x.abs() >= by.y.abs()) {
            (false, _) => by,
            (true, true) => Point::new(by.x, 0.0),
            (true, false) => Point::new(0.0, by.y),
        };
        let wanted = from.translated(by);
        let snapped = if straight {
            SnappedMove::default()
        } else {
            snap_move(wanted, &self.neighbours(), SNAP / self.viewport.zoom)
        };
        let ids = self.selected_ids();
        if let Some(current) = self.board().frame_of(&ids) {
            let target = wanted.translated(snapped.adjustment);
            let by = Point::new(target.x - current.x, target.y - current.y);
            self.apply(Edit::Move { ids, by }, now);
        }
        snapped
    }

    fn resize_to(
        &mut self,
        handle: Handle,
        from: Rect,
        by: Point,
        constrain: bool,
        now: Timestamp,
    ) -> Vec<Guide> {
        let keep_ratio = constrain != self.keeps_proportions(handle);
        let wanted = handle.drag(from, by, keep_ratio);
        let (frame, guides) = if keep_ratio {
            (wanted, Vec::new())
        } else {
            let reach = SNAP / self.viewport.zoom;
            let snapped = snap_resize(wanted, handle, &self.neighbours(), reach);
            (snapped.frame, snapped.guides)
        };
        let ids = self.selected_ids();
        let loose = if keep_ratio {
            self.loose_texts()
        } else {
            Vec::new()
        };
        if let Some(from) = self.board().frame_of(&ids) {
            // The lines of a text decide of its height when only its width is pulled.
            let sideways = matches!(handle, Handle::Left | Handle::Right) && !keep_ratio;
            let to = if sideways {
                Rect::new(frame.x, from.y, frame.width, from.height)
            } else {
                frame
            };
            self.apply(Edit::Resize { ids, from, to }, now);
            self.fit_texts(&loose, now);
        }
        guides
    }

    /// Letters and pictures look wrong when they are squeezed: they need Shift for that.
    fn keeps_proportions(&self, handle: Handle) -> bool {
        let is_delicate =
            |shape: &Shape| matches!(shape.kind, ShapeKind::Image { .. } | ShapeKind::Text { .. });
        !matches!(handle, Handle::Left | Handle::Right) && self.selected_shapes().any(is_delicate)
    }

    fn aim(&mut self, id: ShapeId, end: ArrowEnd, at: Point, straight: bool, now: Timestamp) {
        let Some((tail, head)) = self.board().shape(id).map(Shape::ends) else {
            return;
        };
        let (tail, head) = match end {
            ArrowEnd::Tail if straight => (on_a_straight_line(head, at), head),
            ArrowEnd::Head if straight => (tail, on_a_straight_line(tail, at)),
            ArrowEnd::Tail => (at, head),
            ArrowEnd::Head => (tail, at),
        };
        self.apply(Edit::Aim { id, tail, head }, now);
    }

    fn stretched(&self, from: Point, at: Point, constrain: bool) -> Point {
        if !constrain {
            return at;
        }
        if self.tool == Tool::Arrow {
            return on_a_straight_line(from, at);
        }
        let by = between(from, at);
        let side = by.x.abs().max(by.y.abs());
        from.offset(Point::new(side.copysign(by.x), side.copysign(by.y)))
    }

    /// What does not move, and is on screen or close to it.
    fn neighbours(&self) -> Vec<Rect> {
        let shapes = self.board().shapes.iter();
        shapes
            .filter(|shape| !self.selection.contains(&shape.id))
            .map(Shape::frame)
            .collect()
    }

    pub(super) fn release(&mut self, now: Timestamp) {
        match self.gesture.take() {
            Some(Gesture::Moving { from, clicked, .. }) => {
                self.editor.end_group();
                let moved = self.board().frame_of(&self.selected_ids()) != Some(from);
                if let Some(shape) = clicked.filter(|_| !moved) {
                    self.selection = [shape].into();
                }
            }
            Some(Gesture::Resizing { .. } | Gesture::Aiming { .. }) => self.editor.end_group(),
            Some(Gesture::Drawing { points }) => {
                let Pen {
                    color,
                    stroke_width,
                    ..
                } = self.pen;
                let tolerance = SMOOTHING / self.viewport.zoom;
                if let Some(stroke) = Shape::pen(&points, tolerance, color, stroke_width) {
                    self.apply(Edit::Add(vec![stroke]), now);
                }
            }
            Some(Gesture::Shaping { from, to }) => self.finish_shape(from, to, now),
            Some(Gesture::Panning { .. } | Gesture::Selecting { .. }) | None => {}
        }
    }

    pub(super) fn finish_shape(&mut self, from: Point, to: Point, now: Timestamp) {
        if let Some(shape) = self.shape_between(from, to) {
            self.selection = self
                .apply(Edit::Add(vec![shape]), now)
                .into_iter()
                .collect();
            // One shape at a time: the next thing the user does is to adjust it.
            self.tool = Tool::Select;
        }
    }

    /// The shape drawn by the current tool. A click makes one of the usual size, except for an
    /// arrow, which would point nowhere.
    pub fn shape_between(&self, from: Point, to: Point) -> Option<Shape> {
        let is_click = from.distance(to) * self.viewport.zoom < CLICK;
        let frame = if is_click {
            let Size { width, height } = USUAL_SHAPE;
            Rect::new(from.x - width / 2.0, from.y - height / 2.0, width, height)
        } else {
            Rect::spanning(from, to)
        };
        let fill = self.pen.fill;
        let (kind, bounds) = match self.tool {
            Tool::Rectangle => (ShapeKind::Rectangle { fill }, frame),
            Tool::Ellipse => (ShapeKind::Ellipse { fill }, frame),
            Tool::Arrow if !is_click => {
                let by = between(from, to);
                (ShapeKind::Arrow, Rect::new(from.x, from.y, by.x, by.y))
            }
            _ => return None,
        };
        Some(Shape {
            id: 0,
            kind,
            bounds,
            color: self.pen.color,
            stroke_width: self.pen.stroke_width,
        })
    }

    /// Escape, or the system took the pointer away: everything is as before.
    pub(super) fn interrupt(&mut self) {
        match self.gesture.take() {
            Some(Gesture::Moving { .. } | Gesture::Resizing { .. } | Gesture::Aiming { .. }) => {
                self.editor.abandon_group();
            }
            Some(Gesture::Selecting { kept, .. }) => self.selection = kept,
            _ => {}
        }
    }

    fn double_click(&mut self, now: Timestamp) {
        if self.tool != Tool::Select {
            return;
        }
        match self.under(self.pressed) {
            Some(shape) => self.write_in(shape, now),
            None => self.write_at(self.pressed),
        }
    }
}

fn between(from: Point, to: Point) -> Point {
    Point::new(to.x - from.x, to.y - from.y)
}

/// The point as far as `to`, in the closest of the directions 15 degrees apart.
fn on_a_straight_line(from: Point, to: Point) -> Point {
    let step = 15.0_f32.to_radians();
    let by = between(from, to);
    let angle = (by.y.atan2(by.x) / step).round() * step;
    let length = from.distance(to);
    from.offset(Point::new(length * angle.cos(), length * angle.sin()))
}
