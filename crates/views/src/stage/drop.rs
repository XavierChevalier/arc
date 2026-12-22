//! Rows of the sidebar dropped on the card: by an edge they make a split, elsewhere they show.

use super::frames;
use crate::Element;
use crate::sidebar::DraggedItems;
use crate::view::View;
use solstice_application::Command;
use solstice_application::features::splits::SplitCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_domain::geometry::{Point, Rect};
use solstice_domain::ids::{ItemId, TabId};
use solstice_domain::layout::{Pane, card_drop};
use solstice_domain::workspace::SplitAxis;
use solstice_ui::motion;
use solstice_ui::prelude::*;
use std::rc::Rc;

/// What is on the card, as far as a drop is concerned.
struct Ground {
    card: Rect,
    panes: Vec<Pane>,
    axis: Option<SplitAxis>,
    tabs: Vec<TabId>,
    shown: Option<ItemId>,
}

/// What a drop would do.
struct Landing {
    room: Rect,
    icon: &'static str,
    command: Command,
}

impl Ground {
    fn of(view: &View<'_>) -> Self {
        Self {
            card: view.layout.card,
            panes: view.layout.panes.clone(),
            axis: view.state.active_split(view.window).map(|split| split.axis),
            tabs: view.state.active_panes(view.window),
            shown: view.state.active_item(view.window),
        }
    }

    /// `None` when the items have nothing to do there.
    fn landing(&self, items: &[ItemId], pointer: Point) -> Option<Landing> {
        let tab = items.iter().find_map(|item| match item {
            ItemId::Tab(tab) => Some(*tab),
            _ => None,
        });
        let beside = tab.zip(card_drop(&self.panes, self.axis, pointer));
        if let Some((tab, drop)) = beside {
            let target = *self.tabs.get(drop.pane)?;
            let side = drop.side;
            let split = SplitCommand::With {
                target: target.into(),
                tab,
                side,
            };
            return (target != tab).then(|| Landing {
                room: drop.preview,
                icon: match side.axis() {
                    SplitAxis::Row => "split-right",
                    SplitAxis::Column => "split-down",
                },
                command: split.into(),
            });
        }
        let first = *items.first()?;
        let is_shown = |tab: &TabId| first == ItemId::from(*tab);
        let is_there = self.shown == Some(first) || self.tabs.iter().any(is_shown);
        let is_folder = matches!(first, ItemId::Folder(_));
        (!is_there && !is_folder).then(|| Landing {
            room: self.card,
            icon: "eye",
            command: TabCommand::Activate(first).into(),
        })
    }
}

/// Lets rows be dropped on the card.
pub(super) fn accepts_rows(view: &View<'_>, card: Element) -> Element {
    let ground = Rc::new(Ground::of(view));
    let accent = view.tokens().colors.accent;
    let radius = view.layout.card_radius;
    let hinted = Rc::clone(&ground);
    card.on_drop(move |carried: Carried<'_, DraggedItems>| {
        let pointer = frames::point(carried.spot.position);
        let landing = ground.landing(&carried.payload.0, pointer);
        landing.map_or(Command::Dismiss, |landing| landing.command)
    })
    .drop_hint(move |carried: Carried<'_, DraggedItems>| {
        let pointer = frames::point(carried.spot.position);
        let landing = hinted.landing(&carried.payload.0, pointer)?;
        let room = row()
            .key("drop-room")
            .centered()
            .radius(radius)
            .fill(accent.alpha(0.18))
            .border(2.0, accent)
            .child(icon(landing.icon).square(28.0).color(accent))
            .transition_of(
                [Property::Inset, Property::Width, Property::Height],
                motion::ROWS,
            )
            .presence(Presence::fade().scale(0.97), motion::PANELS);
        Some(frames::placed_in(hinted.card, room, landing.room))
    })
}
