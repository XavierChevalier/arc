//! Arrow keys that move the focus inside a list, a row or a grid.

use super::Ui;
use super::focus::can_reach;
use super::response::Outcome;
use super::scroll::Reveal;
use crate::element::{ArrowAxis, ElementId};
use crate::geometry::Point;
use crate::input::{Key, KeyInput, Modifiers};
use crate::tree::Tree;

impl<M: Clone + 'static> Ui<M> {
    /// Returns whether the key moved the focus, or could have.
    pub(super) fn arrow_key(&mut self, input: &KeyInput, out: &mut Outcome<M>) -> bool {
        if input.modifiers != Modifiers::NONE {
            return false;
        }
        let origin = self.key_origin();
        let mut path = self.tree.path(origin);
        let list = path.find_map(|node| Some((node.id, node.flags.arrows?)));
        drop(path);
        let Some((list, arrows)) = list else {
            return false;
        };
        let items = items_of(&self.tree, list);
        let current = items.iter().position(|id| {
            let mut around = self
                .focused_id()
                .into_iter()
                .flat_map(|id| self.tree.path_of(id));
            around.any(|node| node.id == *id)
        });
        if arrows.axis == ArrowAxis::Vertical
            && let Some(row) = current.and_then(|at| items.get(at))
            && matches!(input.key, Key::ArrowLeft | Key::ArrowRight)
        {
            return self.step_inside(*row, input.key == Key::ArrowRight, out);
        }
        let last = items.len().saturating_sub(1);
        let forward = current.map_or(0, |at| if at == last { 0 } else { at + 1 });
        let back = current.map_or(last, |at| at.checked_sub(1).unwrap_or(last));
        let next = match (&input.key, arrows.axis) {
            (Key::Home, _) => items.first().copied(),
            (Key::End, _) => items.last().copied(),
            (Key::ArrowDown, ArrowAxis::Vertical) | (Key::ArrowRight, ArrowAxis::Horizontal) => {
                items.get(forward).copied()
            }
            (Key::ArrowUp, ArrowAxis::Vertical) | (Key::ArrowLeft, ArrowAxis::Horizontal) => {
                items.get(back).copied()
            }
            (key, ArrowAxis::Grid) => {
                let Some(direction) = direction(key) else {
                    return false;
                };
                match current {
                    Some(current) => self.neighbour(&items, current, direction),
                    None => items.first().copied(),
                }
            }
            _ => return false,
        };
        self.go_to(next, out);
        if let Some(next) = next.filter(|_| arrows.chooses) {
            self.activate(next, out);
        }
        out.consumed = true;
        true
    }

    /// Goes through a row and its own buttons. Rows without any leave these keys to others.
    fn step_inside(&mut self, row: ElementId, forward: bool, out: &mut Outcome<M>) -> bool {
        let mut stops = vec![row];
        stops.extend(self.focusable_inside(row));
        let at = stops.iter().position(|id| Some(*id) == self.focused_id());
        let Some(at) = at.filter(|_| stops.len() > 1) else {
            return false;
        };
        let next = if forward {
            stops.get(at + 1)
        } else {
            at.checked_sub(1).and_then(|before| stops.get(before))
        };
        self.go_to(next.copied(), out);
        out.consumed = true;
        true
    }

    pub(super) fn focusable_inside(&self, id: ElementId) -> Vec<ElementId> {
        focusable_inside(&self.tree, id)
    }

    /// Who takes the focus of an item that is gone from its list: the next one, or else the one
    /// before. Closing rows with the keyboard would otherwise mean finding the list again.
    pub(super) fn heir(&self, gone: ElementId, previous: &Tree<M>) -> Option<ElementId> {
        let mut around = previous.path_of(gone);
        let list = around.find(|node| node.flags.arrows.is_some())?.id;
        let items = items_of(previous, list);
        let at = items
            .iter()
            .position(|item| previous.is_within(gone, *item))?;
        let (before, after) = items.split_at(at);
        let stays = |id: &&ElementId| self.tree.find(**id).is_some_and(can_reach);
        let heir = after.iter().find(stays);
        heir.or_else(|| before.iter().rev().find(stays)).copied()
    }

    pub(super) fn go_to(&mut self, next: Option<ElementId>, out: &mut Outcome<M>) {
        if let Some(id) = next {
            self.set_focus(next, out);
            self.reveals.push(Reveal::Id(id));
            out.redraw = true;
        }
    }

    /// The closest element in a direction. Being in line counts more than being near.
    fn neighbour(&self, items: &[ElementId], from: usize, towards: Point) -> Option<ElementId> {
        let center = |id: &ElementId| {
            let [x, y] = self.tree.find(*id)?.place.window_rect().center();
            Some(Point::new(x, y))
        };
        let start = center(&items[from])?;
        let distance = |id: &ElementId| {
            let way = center(id)? - start;
            let ahead = way.x * towards.x + way.y * towards.y;
            let aside = (way.x * towards.y).abs() + (way.y * towards.x).abs();
            (ahead > 1.0).then_some(ahead + 3.0 * aside)
        };
        let candidates = items.iter().filter_map(|id| Some((*id, distance(id)?)));
        let closest = candidates.min_by(|(_, a), (_, b)| a.total_cmp(b));
        closest.map(|(id, _)| id)
    }
}

/// Everything that can have the focus inside an element, except in what opens from it.
fn focusable_inside<M>(tree: &Tree<M>, id: ElementId) -> Vec<ElementId> {
    let Some(index) = tree.index.get(&id).copied() else {
        return Vec::new();
    };
    let mut inside = Vec::new();
    tree.walk(index, |node| !node.flags.popup, &mut inside);
    let nodes = inside.into_iter().skip(1).map(|index| &tree.nodes[index]);
    nodes
        .filter(|node| can_reach(node))
        .map(|node| node.id)
        .collect()
}

/// What arrows go through in a list: the buttons inside a row are not rows.
fn items_of<M>(tree: &Tree<M>, list: ElementId) -> Vec<ElementId> {
    let mut items: Vec<ElementId> = Vec::new();
    for id in focusable_inside(tree, list) {
        // In reading order, what is inside a row comes right after it.
        if items.last().is_none_or(|row| !tree.is_within(id, *row)) {
            items.push(id);
        }
    }
    items
}

fn direction(key: &Key) -> Option<Point> {
    Some(match key {
        Key::ArrowUp => Point::new(0.0, -1.0),
        Key::ArrowDown => Point::new(0.0, 1.0),
        Key::ArrowLeft => Point::new(-1.0, 0.0),
        Key::ArrowRight => Point::new(1.0, 0.0),
        _ => return None,
    })
}
