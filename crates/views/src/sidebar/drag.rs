//! Rows picked up, and where they can be put down.

use super::kit::Kit;
use crate::Element;
use solstice_application::Command;
use solstice_application::features::tabs::TabCommand;
use solstice_domain::geometry::{Point as Spot, Rect as Area};
use solstice_domain::ids::ItemId;
use solstice_domain::layout::{
    Indicator, ROW_RADIUS, SidebarDrop, SidebarRow, SidebarZones, sidebar_drop,
};
use solstice_ui::Lift;
use solstice_ui::controls::Tokens;
use solstice_ui::prelude::*;
use solstice_ui::scene::{Border, Command as Paint, Fill, Quad, Scene};
use std::rc::Rc;

/// What the pointer carries: tabs, splits or folders, from the top to the bottom of the sidebar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DraggedItems(pub Vec<ItemId>);

impl DraggedItems {
    /// Dragging one of the selected rows takes them all.
    pub(super) fn with(kit: &Kit, item: ItemId) -> Self {
        if kit.selects_with_others(item) {
            Self(kit.selection.to_vec())
        } else {
            Self(vec![item])
        }
    }

    fn first(&self) -> Option<ItemId> {
        self.0.first().copied()
    }
}

/// Most rows have no surface of their own: in the hand, they lie on a panel to stay readable over
/// the others.
pub(super) fn in_hand(tokens: &Tokens) -> Lift {
    let shadow = Shadow {
        color: tokens.colors.shadow,
        blur: 18.0,
        spread: 0.0,
        offset: [0.0, 6.0],
    };
    Lift {
        opacity: 0.96,
        // Clear of the line that shows where it would land.
        hang: Point::new(12.0, 24.0),
        ..Lift::new(tokens.colors.panel, shadow)
    }
}

/// Rows that something can be dropped between or into, placed from the top left of the list.
pub(super) type Landing = Rc<[SidebarRow]>;

/// Lets an element receive rows. `origin` is where the list starts, seen from the element.
pub(super) fn receive(element: Element, rows: &Landing, origin: Spot, color: Color) -> Element {
    let aim = {
        let rows = rows.clone();
        move |carried: Carried<'_, DraggedItems>| {
            let bounds = carried.spot.bounds;
            let origin = Spot::new(bounds.x + origin.x, bounds.y + origin.y);
            let rows: Vec<_> = rows.iter().map(|row| moved(*row, origin)).collect();
            let zones = SidebarZones {
                favorites: None,
                rows: &rows,
            };
            let pointer = carried.spot.position;
            sidebar_drop(
                &zones,
                carried.payload.first()?,
                Spot::new(pointer.x, pointer.y),
            )
        }
    };
    aimed(element, aim, color)
}

/// Shows where the rows would land, and puts them there.
pub(super) fn aimed(
    element: Element,
    aim: impl Fn(Carried<'_, DraggedItems>) -> Option<SidebarDrop> + 'static,
    color: Color,
) -> Element {
    let aim = Rc::new(aim);
    let seen = aim.clone();
    element
        .drop_line(move |carried: Carried<'_, DraggedItems>, scene| {
            if let Some(drop) = seen(carried) {
                paint(drop.indicator, color, scene);
            }
        })
        .on_drop_if(move |carried: Carried<'_, DraggedItems>| {
            let items = carried.payload.0.clone();
            let to = aim(carried)?.destination;
            Some(Command::from(TabCommand::Move { items, to }))
        })
}

fn moved(row: SidebarRow, by: Spot) -> SidebarRow {
    let rect = Area {
        x: row.rect.x + by.x,
        y: row.rect.y + by.y,
        ..row.rect
    };
    SidebarRow { rect, ..row }
}

/// A line with a dot at its start, or the outline of what opens.
fn paint(indicator: Indicator, color: Color, scene: &mut Scene) {
    const DOT: f32 = 7.0;
    match indicator {
        Indicator::Line(area) => {
            // Between two pebbles, the line stands.
            if area.height > area.width {
                return line(area, color, scene);
            }
            let middle = area.y + area.height / 2.0;
            let after = Area::new(area.x + DOT, area.y, area.width - DOT, area.height);
            line(after, color, scene);
            line(
                Area::new(area.x, middle - DOT / 2.0, DOT, DOT),
                color,
                scene,
            );
        }
        Indicator::Into(area) => outline(area, ROW_RADIUS, color, scene),
    }
}

/// A bar with round ends.
pub(super) fn line(area: Area, color: Color, scene: &mut Scene) {
    let radius = area.width.min(area.height) / 2.0;
    scene.push(shape(area, radius, color.into(), None));
}

/// Around something that opens to take what is dropped.
pub(super) fn outline(area: Area, radius: f32, color: Color, scene: &mut Scene) {
    let radius = radius.min(area.height / 2.0);
    let border = Border { width: 2.0, color };
    scene.push(shape(area, radius, color.alpha(0.16).into(), Some(border)));
}

fn shape(area: Area, radius: f32, fill: Fill, border: Option<Border>) -> Paint {
    Paint::Quad(Quad {
        rect: Rect::new(area.x, area.y, area.width.max(0.0), area.height),
        corners: Corners::all(radius),
        fill,
        border,
        shadow: None,
    })
}
