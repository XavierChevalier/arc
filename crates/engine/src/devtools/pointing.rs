//! The element the user pointed at, shown by the developer tools.
//!
//! Chromium only does this for the tools it opens itself, in a window of the system.

use super::protocol::Command;
use super::worlds::Session;
use crate::locks::lock;
use crate::mapping::address::devtools_address;
use crate::mapping::zoom::factor;
use crate::page::{Page, Role};
use serde::Deserialize;
use serde_json::{Value, json};
use solstice_domain::geometry::Point;
use solstice_domain::page::Disposition;
use std::sync::Arc;

/// An element, for the developer tools.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Wanted {
    /// The frame that numbered it, when it runs in another process than the page: the same number
    /// names something else there.
    pub(super) frame: Option<String>,
    pub(super) node: i64,
}

/// In CSS pixels, from the corner of what the page or the frame has on screen.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Place {
    x: f64,
    y: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Layout {
    css_visual_viewport: Viewport,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Viewport {
    page_x: f64,
    page_y: f64,
}

/// Where an element is. Corners go round clockwise, from the first one of the text.
#[derive(Debug, Deserialize)]
struct Shape {
    content: [f64; 8],
    border: [f64; 8],
    /// Of the border, before any transformation.
    width: f64,
    height: f64,
}

impl Shape {
    /// The same place for the page shown in this frame, unless it is on its border. The frame may
    /// be turned or stretched.
    fn enter(&self, place: Place) -> Option<Place> {
        let [x, y, right_x, right_y, .., down_x, down_y] = self.border;
        let (right, down) = ((right_x - x, right_y - y), (down_x - x, down_y - y));
        let surface = right.0 * down.1 - right.1 * down.0;
        if surface == 0.0 {
            return None;
        }
        let flat = |place: Place| {
            let (across, along) = (place.x - x, place.y - y);
            Place {
                x: (across * down.1 - along * down.0) / surface * self.width,
                y: (right.0 * along - right.1 * across) / surface * self.height,
            }
        };
        let [start_x, start_y, _, _, end_x, end_y, ..] = self.content;
        let corner = |x, y| flat(Place { x, y });
        let (start, end) = (corner(start_x, start_y), corner(end_x, end_y));
        let place = flat(place);
        let is_inside = (start.x..end.x).contains(&place.x) && (start.y..end.y).contains(&place.y);
        is_inside.then_some(Place {
            x: place.x - start.x,
            y: place.y - start.y,
        })
    }
}

impl Page {
    /// Asks for the developer tools, and has them show what is at `position` once they listen.
    pub(crate) fn show_in_tools(self: &Arc<Self>, position: Point) {
        let Some(tab) = self.tab().filter(|_| self.role == Role::Content) else {
            return;
        };
        self.want(None);
        let zoom = factor(lock(&self.view).zoom_level);
        let place = Place {
            x: f64::from(position.x) / zoom,
            y: f64::from(position.y) / zoom,
        };
        // At once: the page may move while the tools open.
        self.look_at(Session::Page, None, place);
        self.open_for_user(devtools_address(tab.0), Disposition::Split);
    }

    /// Goes from frame to frame: each knows what it shows, but nothing of those of other sites.
    fn look_at(self: &Arc<Self>, session: Session, frame: Option<String>, place: Place) {
        let measure = Command::new("Page.getLayoutMetrics", json!({}));
        self.ask(&session.clone(), &measure, move |page, layout| {
            let Some(layout) = understood::<Layout>(layout) else {
                return;
            };
            let view = layout.css_visual_viewport;
            // Only whole pixels are understood.
            #[expect(clippy::cast_possible_truncation, reason = "pages are not that large")]
            let whole = |length: f64| length.floor() as i64;
            let place_in_page = json!({
                "x": whole(view.page_x + place.x),
                "y": whole(view.page_y + place.y),
            });
            let find = Command::new("DOM.getNodeForLocation", place_in_page);
            page.ask(&session.clone(), &find, move |page, found| {
                let node = found.ok().and_then(|found| found["backendNodeId"].as_i64());
                if let Some(node) = node {
                    page.look_into(session, Wanted { frame, node }, place);
                }
            });
        });
    }

    /// Keeps the element, unless it shows the page of another site: goes on in there.
    fn look_into(self: &Arc<Self>, session: Session, found: Wanted, place: Place) {
        let which = json!({ "backendNodeId": found.node });
        let describe = Command::new("DOM.describeNode", which.clone());
        self.ask(&session.clone(), &describe, move |page, reply| {
            let shown = reply.ok().and_then(|reply| {
                let frame = reply["node"]["frameId"].as_str()?.to_owned();
                let inside = page
                    .session_of(&frame)
                    .filter(|inside| *inside != session)?;
                Some((frame, inside))
            });
            let Some((frame, inside)) = shown else {
                page.want(Some(found));
                return;
            };
            let measure = Command::new("DOM.getBoxModel", which);
            page.ask(&session, &measure, move |page, reply| {
                let model = reply.map(|mut reply| reply["model"].take());
                let entered = understood::<Shape>(model).and_then(|shape| shape.enter(place));
                match entered {
                    Some(place) => page.look_at(inside, Some(frame), place),
                    None => page.want(Some(found)),
                }
            });
        });
    }

    fn want(&self, element: Option<Wanted>) {
        lock(&self.tools.state).inspection.wanted = element;
        self.show_wanted();
    }
}

fn understood<T: serde::de::DeserializeOwned>(reply: Result<Value, String>) -> Option<T> {
    serde_json::from_value(reply.ok()?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame of 100 × 50 at (10, 20), with a border and a margin inside of 5 in all.
    fn frame() -> Shape {
        Shape {
            border: [10.0, 20.0, 110.0, 20.0, 110.0, 70.0, 10.0, 70.0],
            content: [15.0, 25.0, 105.0, 25.0, 105.0, 65.0, 15.0, 65.0],
            width: 100.0,
            height: 50.0,
        }
    }

    fn at(x: f64, y: f64) -> Place {
        Place { x, y }
    }

    #[test]
    fn a_place_is_counted_from_the_corner_of_the_frame() {
        assert_eq!(frame().enter(at(15.0, 25.0)), Some(at(0.0, 0.0)));
        assert_eq!(frame().enter(at(45.0, 35.0)), Some(at(30.0, 10.0)));
    }

    #[test]
    fn the_border_of_a_frame_is_not_in_the_page_it_shows() {
        for place in [
            at(12.0, 40.0),
            at(107.0, 40.0),
            at(40.0, 22.0),
            at(40.0, 67.0),
        ] {
            assert_eq!(frame().enter(place), None, "{place:?}");
        }
    }

    #[test]
    fn a_frame_drawn_twice_as_large_keeps_its_own_pixels() {
        let double = |corners: [f64; 8]| corners.map(|side| side * 2.0);
        let shape = Shape {
            border: double(frame().border),
            content: double(frame().content),
            ..frame()
        };
        assert_eq!(shape.enter(at(90.0, 70.0)), Some(at(30.0, 10.0)));
    }

    #[test]
    fn a_frame_turned_by_a_quarter_is_entered_the_right_way() {
        // What was to the right is below, what was below is to the left.
        let shape = Shape {
            border: [-20.0, 10.0, -20.0, 110.0, -70.0, 110.0, -70.0, 10.0],
            content: [-25.0, 15.0, -25.0, 105.0, -65.0, 105.0, -65.0, 15.0],
            ..frame()
        };
        assert_eq!(shape.enter(at(-35.0, 45.0)), Some(at(30.0, 10.0)));
    }

    #[test]
    fn a_frame_without_a_surface_is_not_entered() {
        let shape = Shape {
            border: [10.0; 8],
            content: [10.0; 8],
            ..frame()
        };
        assert_eq!(shape.enter(at(10.0, 10.0)), None);
    }
}
