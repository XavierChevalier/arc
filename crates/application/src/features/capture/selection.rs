//! The area of the page the user draws.

use crate::features::boards::PointerPhase;
use crate::ports::engine::CaptureArea;
use solstice_domain::canvas::Handle;
use solstice_domain::geometry::{Point, Rect};

/// How far from a handle it can still be caught.
const REACH: f32 = 12.0;
/// An area narrower than this was meant as a click.
const SMALLEST: f32 = 8.0;

/// In the coordinates of the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CapturePointer {
    pub phase: PointerPhase,
    pub position: Point,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Selection {
    /// In the coordinates of the window, within the page.
    pub area: Option<Rect>,
    /// What the held pointer does to it.
    pub grip: Option<Grip>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grip {
    pub kind: GripKind,
    /// Where the button went down.
    from: Point,
    before: Option<Rect>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GripKind {
    Drawing,
    Moving(Rect),
    Resizing(Rect, Handle),
}

impl Selection {
    pub(super) fn point(&mut self, pointer: CapturePointer, page: Rect) {
        let at = within(page, pointer.position);
        match pointer.phase {
            PointerPhase::Down => self.press(pointer.position, page),
            PointerPhase::Move => self.drag(pointer.position, at, page),
            PointerPhase::Up => self.release(),
            PointerPhase::Cancel => {
                if let Some(grip) = self.grip.take() {
                    self.area = grip.before;
                }
            }
        }
    }

    fn press(&mut self, position: Point, page: Rect) {
        self.release();
        let before = self.area;
        let held = before.and_then(|area| {
            Handle::at(area, position, REACH)
                .map(|handle| GripKind::Resizing(area, handle))
                .or_else(|| area.contains(position).then_some(GripKind::Moving(area)))
        });
        let (kind, from) = match held {
            Some(kind) => (kind, position),
            None => (GripKind::Drawing, within(page, position)),
        };
        self.grip = Some(Grip { kind, from, before });
        if kind == GripKind::Drawing {
            self.area = None;
        }
    }

    fn drag(&mut self, position: Point, at: Point, page: Rect) {
        let Some(Grip { kind, from, .. }) = self.grip else {
            return;
        };
        let by = Point::new(position.x - from.x, position.y - from.y);
        self.area = Some(match kind {
            GripKind::Drawing => Rect::spanning(from, at),
            GripKind::Moving(area) => kept_in(page, area.translated(by)),
            GripKind::Resizing(area, handle) => cut(page, handle.drag(area, by, false)),
        });
    }

    fn release(&mut self) {
        self.grip = None;
        self.area = self
            .area
            .filter(|area| area.width >= SMALLEST && area.height >= SMALLEST);
    }

    pub(super) fn nudge(&mut self, by: Point, page: Rect) {
        self.area = Some(self.area.map_or_else(
            || middle_of(page),
            |area| kept_in(page, area.translated(by)),
        ));
    }

    pub(super) fn stretch(&mut self, by: Point, page: Rect) {
        self.area = Some(self.area.map_or_else(
            || middle_of(page),
            |area| cut(page, Handle::BottomRight.drag(area, by, false)),
        ));
    }

    /// The area in pixels of the page, whole ones.
    pub(super) fn region(&self, page: Rect, zoom: f32) -> Option<CaptureArea> {
        let area = self.area?;
        let zoom = if zoom > 0.0 { zoom } else { 1.0 };
        let pixel = |position: f32, origin: f32| ((position - origin) / zoom).round().max(0.0);
        let (left, top) = (pixel(area.x, page.x), pixel(area.y, page.y));
        let (right, bottom) = (pixel(area.right(), page.x), pixel(area.bottom(), page.y));
        Some(CaptureArea::Region {
            x: left as u32,
            y: top as u32,
            width: (right - left).max(1.0) as u32,
            height: (bottom - top).max(1.0) as u32,
        })
    }
}

/// The closest point of the page.
fn within(page: Rect, point: Point) -> Point {
    Point::new(
        point.x.clamp(page.x, page.right()),
        point.y.clamp(page.y, page.bottom()),
    )
}

/// Pushed back inside the page, at its size.
fn kept_in(page: Rect, area: Rect) -> Rect {
    let x = area.x.min(page.right() - area.width).max(page.x);
    let y = area.y.min(page.bottom() - area.height).max(page.y);
    Rect { x, y, ..area }
}

/// The part that is on the page.
fn cut(page: Rect, area: Rect) -> Rect {
    Rect::spanning(
        within(page, Point::new(area.x, area.y)),
        within(page, Point::new(area.right(), area.bottom())),
    )
}

fn middle_of(page: Rect) -> Rect {
    page.inset(page.width.min(page.height) / 4.0)
}
