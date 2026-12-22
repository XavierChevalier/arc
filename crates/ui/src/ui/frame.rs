//! From a view to a scene.

use super::dresser::{Dresser, Pace};
use super::mood::Light;
use super::past::Past;
use super::response::{Frame, Outcome, Stats, SurfacePlacement};
use super::{Ui, glide};
use crate::element::{Content, Element, column};
use crate::geometry::Viewport;
use crate::layout::{confine_floating, is_visible, place, solve};
use crate::paint::{Canvas, paint};
use crate::scene::Scene;
use crate::style::{LayoutStyle, Prop};
use crate::time::{Time, Wake};
use crate::tree::{Node, Tree};

impl<M: Clone + 'static> Ui<M> {
    /// Lays out and paints a view.
    pub fn frame(&mut self, view: Element<M>, viewport: Viewport, now: Time) -> Frame<M> {
        self.now = now;
        self.moving = self.values.end_of_frame(now);
        let pace = self.pace();
        let mut out = Outcome::default();
        self.follow_intent(&mut out);
        out.redraw = false;

        let mut previous = self.grow(view, viewport);
        self.forget_vanished(&previous, &mut out);
        self.forget_popups();
        self.sync_fields();
        self.settle_focus(&previous, &mut out);
        let caret_wake = self.show_fields();
        self.dress(&previous, pace);
        confine_floating(&mut self.tree, viewport);

        let fonts = self.fonts.clone();
        let mut engine = fonts.lock();
        engine.begin_frame();
        let before = engine.work();
        let departures = glide::departures(&self.tree, &previous);
        if viewport == self.viewport {
            self.tree.reuse_measures(&mut previous);
        }
        self.viewport = viewport;
        let measured = solve(&mut self.tree, viewport, &mut engine);
        let caret = self.takes_caret_reveal();
        let caret = caret.then(|| self.caret_area(&mut engine)).flatten();
        self.scroll_contents(&previous, caret, pace);
        self.glide(departures, pace);
        place(&mut self.tree, viewport);
        self.scheduled = self.place_scrollbars(pace).or_sooner(caret_wake);
        self.watch_swipe(&mut out);
        self.move_lifted(&mut out);
        // Things may have moved under a still pointer.
        self.update_hover(&mut out);
        self.follow_up(&mut out);
        let expiry_wake = self.count_down(&previous, &mut out);
        self.scheduled = self.scheduled.or_sooner(expiry_wake);

        let text_input = self.text_input_area(&mut engine);
        let mut scene = Scene::default();
        let canvas = Canvas {
            engine: &mut engine,
            viewport,
            clock: self.clock(),
            scene: &mut scene,
        };
        paint(&mut self.tree, canvas);
        if let Some(lifted) = self.lifted() {
            lifted.paint(now, &mut scene);
        }
        // Over the copy, which often hides the very place it is aimed at.
        self.paint_drop_line(&mut scene);
        self.stats = Stats {
            elements: self.tree.nodes.len(),
            measured,
            shaped: engine.work().shaped - before.shaped,
            shaped_bytes: engine.work().shaped_bytes - before.shaped_bytes,
            wrapped: engine.work().wrapped - before.wrapped,
        };
        Frame {
            scene,
            cursor: self.cursor(),
            wake: self.wake(out.redraw),
            messages: out.messages,
            passthrough: out.passthrough,
            surfaces: self.surfaces(),
            text_input,
        }
    }

    /// Replaces the tree with that of a new view. Returns the previous one.
    fn grow(&mut self, view: Element<M>, viewport: Viewport) -> Tree<M> {
        let tooltip = self.tooltip_element();
        self.tooltip_shown = tooltip.is_some();
        let view = root(view, viewport).children(tooltip);
        let hint = self.drop_hint();
        let mut previous = std::mem::take(&mut self.tree);
        let mut past = Past {
            previous: &mut previous,
            memory: &self.memory,
            open: &self.popups.open,
            hint,
            window: viewport.size.height,
            now: self.now,
        };
        self.tree = Tree::build(view, &mut past);
        previous
    }

    pub(super) fn pace(&self) -> Pace {
        Pace {
            now: self.now,
            reduced: self.reduced_motion,
        }
    }

    /// Gives every element its style of the moment.
    fn dress(&mut self, previous: &Tree<M>, pace: Pace) {
        self.interaction.dragged = self.carrying.as_ref().map(|carrying| carrying.source);
        self.interaction.drop_target = self.carrying.as_ref().and_then(|carrying| carrying.over);
        let focus = &self.interaction.focus;
        let visible = focus.current.filter(|_| focus.by_keyboard);
        self.interaction.keyboard_path = visible
            .map(|id| self.tree.path_of(id).map(|node| node.id).collect())
            .unwrap_or_default();
        let mut dresser = Dresser {
            interaction: &self.interaction,
            memory: &mut self.memory,
            previous,
            pace,
            moving: false,
            light: Light::default(),
        };
        self.tree.dress(&mut dresser);
        self.moving |= dresser.moving;
    }

    /// The time for what never stops moving, unless it should.
    fn clock(&mut self) -> f64 {
        if self.reduced_motion {
            return 0.0;
        }
        let ticking =
            |node: &Node<M>| matches!(node.content, Content::Clock(_)) && is_visible(&node.place);
        self.moving |= self.tree.nodes.iter().any(ticking);
        self.now.as_millis()
    }

    fn forget_vanished(&mut self, previous: &Tree<M>, out: &mut Outcome<M>) {
        self.leave_vanished(previous, out);
        let pressed = self.interaction.press.map(|press| press.id);
        if self.carrying.is_none() && pressed.is_some_and(|id| !self.tree.contains(id)) {
            self.cancel_press(Some(previous), out);
        }
        let captured = self.interaction.captured;
        self.interaction.captured = captured.filter(|id| self.tree.contains(*id));
        let tree = &self.tree;
        self.memory.retain(|id| tree.find(id).is_some());
    }

    pub(super) fn wake(&self, redraw: bool) -> Wake {
        if redraw || self.moving {
            return Wake::Now;
        }
        let scheduled = self.scheduled.or_sooner(self.tooltip_wake());
        match scheduled.or_sooner(self.popup_wake()) {
            Wake::At(time) if time <= self.now => Wake::Now,
            wake => wake,
        }
    }

    fn surfaces(&self) -> Vec<SurfacePlacement> {
        let nodes = self.tree.nodes.iter();
        let surfaces = nodes.filter_map(|node| {
            Some(SurfacePlacement {
                surface: node.surface()?,
                rect: node.place.rect,
                visible: is_visible(&node.place),
            })
        });
        surfaces.collect()
    }
}

/// Puts the view in an invisible element as large as the window. The view fills it, unless it has
/// a height of its own.
fn root<M>(mut view: Element<M>, viewport: Viewport) -> Element<M> {
    let mut defaults = vec![Prop::MinWidth(0.0.into()), Prop::MinHeight(0.0.into())];
    if !view
        .props
        .iter()
        .any(|prop| matches!(prop, Prop::Height(_)))
    {
        defaults.push(Prop::Grow(1.0));
    }
    // Placed first, so that the choices of the view win.
    view.props.splice(0..0, defaults);
    column()
        .size(viewport.size.width, viewport.size.height)
        .child(view)
}
