//! Where nodes are.
//!
//! Chromium places each node in the space of the nearest one that scrolls or has a layer of its
//! own. We keep it this way, so that scrolling a page of ten thousand nodes changes one of them:
//! assistive technologies follow the transforms.

use super::report::{Area, Description, Location};
use accesskit::{Affine, Rect, Vec2};

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Place {
    area: Area,
    /// The node whose content this one is placed in. The root of the document when there is none.
    pub(super) container: Option<i64>,
    transform: Affine,
    /// How far its content went.
    pub(super) scroll: Vec2,
}

impl Place {
    pub(super) fn new(node: &Description) -> Self {
        let scrolled = |name| node.attributes.number(name).unwrap_or_default();
        Self {
            area: node.location,
            container: node.offset_container_id.filter(|id| *id != node.id),
            transform: node
                .transform
                .as_deref()
                .and_then(affine)
                .unwrap_or_default(),
            scroll: Vec2::new(scrolled("scrollX"), scrolled("scrollY")),
        }
    }

    pub(super) fn go_to(&mut self, location: &Location) {
        self.area = location.bounds;
        self.container = location.offset_container_id;
        self.transform = location
            .transform
            .as_deref()
            .and_then(affine)
            .unwrap_or_default();
    }

    /// From the space of what the node holds to the one it is placed in.
    pub(super) fn of_content(&self) -> Affine {
        let corner = Vec2::new(self.area.x - self.scroll.x, self.area.y - self.scroll.y);
        self.transform * Affine::translate(corner)
    }

    /// Of the node itself, among what it holds.
    pub(super) fn in_content(&self) -> Option<Rect> {
        let origin = self.scroll.to_point();
        self.has_size()
            .then(|| Rect::from_origin_size(origin, (self.area.width, self.area.height)))
    }

    /// Of the node, in the space of its container.
    pub(super) fn in_container(&self) -> Option<Rect> {
        let area = Rect::from_origin_size(
            (self.area.x, self.area.y),
            (self.area.width, self.area.height),
        );
        self.has_size()
            .then(|| self.transform.transform_rect_bbox(area))
    }

    /// Some nodes, such as those made of what floats, have none: they are where their content is.
    fn has_size(&self) -> bool {
        self.area.width > 0.0 || self.area.height > 0.0
    }
}

/// Reads the matrix Chromium writes, by rows: "[ a c 0 e\n b d 0 f\n … ]".
fn affine(written: &str) -> Option<Affine> {
    let numbers = written.split(|c: char| c.is_whitespace() || matches!(c, '[' | ']' | ','));
    let numbers: Vec<f64> = numbers
        .filter(|word| !word.is_empty())
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    let [xx, xy, _, x, yx, yy, _, y, ..] = numbers[..] else {
        return None;
    };
    let matrix = Affine::new([xx, yx, xy, yy, x, y]);
    // Something turned on its side cannot be reached through its own space.
    (matrix.is_finite() && matrix.determinant() != 0.0).then_some(matrix)
}
