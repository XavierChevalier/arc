//! Carrying things from one element to another.

use super::Element;
use crate::geometry::Point;
use crate::input::Modifiers;
use crate::scene::{Rect, Scene};
use std::any::Any;
use std::rc::Rc;

/// Something being carried, over an element that wants it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Carried<'a, T> {
    pub payload: &'a T,
    pub spot: Spot,
}

/// Where the pointer is while it carries something.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    /// In window coordinates.
    pub position: Point,
    /// The element below, in window coordinates.
    pub bounds: Rect,
    pub modifiers: Modifiers,
}

impl Spot {
    /// The position within the element: zero at its top left corner, one at the opposite one.
    pub fn share(&self) -> Point {
        let share = |at: f32, length: f32| (at / length.max(1.0)).clamp(0.0, 1.0);
        Point::new(
            share(self.position.x - self.bounds.x, self.bounds.width),
            share(self.position.y - self.bounds.y, self.bounds.height),
        )
    }
}

type Payload = Rc<dyn Any>;

/// Makes a message if the payload has the right type.
type MakeFrom<M> = Box<dyn Fn(&dyn Any, Spot) -> Option<M>>;

struct Acceptor<M>(MakeFrom<M>, fn(&dyn Any) -> bool);

impl<M> Acceptor<M> {
    fn new<T: 'static>(make: impl Fn(Carried<'_, T>) -> Option<M> + 'static) -> Self {
        let make = move |payload: &dyn Any, spot| {
            let payload = payload.downcast_ref::<T>()?;
            make(Carried { payload, spot })
        };
        Self(Box::new(make), <dyn Any>::is::<T>)
    }
}

/// Draws where the payload would land. Returns whether it has the right type.
type PaintHint = Box<dyn Fn(&dyn Any, Spot, &mut Scene) -> bool>;

/// Something to do once the payload has stayed over an element.
pub(crate) struct Rest<M> {
    pub millis: f64,
    pub message: M,
    accepts: fn(&dyn Any) -> bool,
}

/// What an element does with things carried by the pointer.
pub(crate) struct Transfer<M> {
    pub payload: Option<Payload>,
    over: Vec<Acceptor<M>>,
    drop: Vec<Acceptor<M>>,
    hints: Vec<PaintHint>,
    rest: Option<Rest<M>>,
    pub leave: Option<M>,
}

impl<M> Default for Transfer<M> {
    fn default() -> Self {
        Self {
            payload: None,
            over: Vec::new(),
            drop: Vec::new(),
            hints: Vec::new(),
            rest: None,
            leave: None,
        }
    }
}

impl<M> Transfer<M> {
    pub(crate) fn accepts(&self, payload: &dyn Any) -> bool {
        self.over
            .iter()
            .chain(&self.drop)
            .any(|Acceptor(_, accepts)| accepts(payload))
    }

    pub(crate) fn is_target(&self) -> bool {
        !self.over.is_empty() || !self.drop.is_empty() || self.rest.is_some()
    }

    pub(crate) fn paint_hint(&self, payload: &dyn Any, spot: Spot, scene: &mut Scene) {
        for paint in &self.hints {
            if paint(payload, spot, scene) {
                return;
            }
        }
    }

    pub(crate) fn rest_for(&self, payload: &dyn Any) -> Option<&Rest<M>> {
        let rest = self.rest.as_ref();
        rest.filter(|rest| (rest.accepts)(payload))
    }

    pub(crate) fn hovered(&self, payload: &dyn Any, spot: Spot) -> Option<M> {
        self.over
            .iter()
            .find_map(|Acceptor(make, _)| make(payload, spot))
    }

    pub(crate) fn dropped(&self, payload: &dyn Any, spot: Spot) -> Option<M> {
        self.drop
            .iter()
            .find_map(|Acceptor(make, _)| make(payload, spot))
    }
}

impl<M> Element<M> {
    fn transfer(&mut self) -> &mut Transfer<M> {
        self.handlers().transfer.get_or_insert_default()
    }

    /// Lets the pointer pick the element up. A lifted copy follows the pointer anywhere in the
    /// window, above pages too, until the button is released or Escape is pressed.
    ///
    /// Elements that want this type of `payload` hear about it with [`Self::on_carried_over`] and
    /// [`Self::on_drop`]; the element itself may follow the gesture with [`Self::on_drag`].
    pub fn draggable<T: 'static>(mut self, payload: T) -> Self {
        self.transfer().payload = Some(Rc::new(payload));
        self
    }

    /// Sent each time the pointer moves over the element while it carries a `T`.
    pub fn on_carried_over<T: 'static>(
        mut self,
        make: impl Fn(Carried<'_, T>) -> M + 'static,
    ) -> Self {
        let make = move |carried: Carried<'_, T>| Some(make(carried));
        self.transfer().over.push(Acceptor::new(make));
        self
    }

    /// Sent when what the pointer carries goes away from the element, or when the user gives up.
    pub fn on_carried_away(mut self, message: M) -> Self {
        self.transfer().leave = Some(message);
        self
    }

    /// Draws over everything, in window coordinates, while the pointer carries a `T` over an
    /// element that wants it: the line that shows where it would land.
    pub fn drop_hint<T: 'static>(
        mut self,
        paint: impl Fn(Carried<'_, T>, &mut Scene) + 'static,
    ) -> Self {
        let paint = move |payload: &dyn Any, spot, scene: &mut Scene| {
            let payload = payload.downcast_ref::<T>();
            if let Some(payload) = payload {
                paint(Carried { payload, spot }, scene);
            }
            payload.is_some()
        };
        self.transfer().hints.push(Box::new(paint));
        self
    }

    /// Sent once when a `T` has been carried over the element, or over a descendant, for this
    /// long: folders that open by themselves. The element around may be the one that takes it.
    pub fn on_carried_rest<T: 'static>(mut self, millis: f64, message: M) -> Self {
        self.transfer().rest = Some(Rest {
            millis,
            message,
            accepts: <dyn Any>::is::<T>,
        });
        self
    }

    /// Sent when a `T` is dropped on the element.
    pub fn on_drop<T: 'static>(self, make: impl Fn(Carried<'_, T>) -> M + 'static) -> Self {
        self.on_drop_if(move |carried: Carried<'_, T>| Some(make(carried)))
    }

    /// Like [`Self::on_drop`], for an element that has no place for everything: without a message,
    /// the thing goes back where it was.
    pub fn on_drop_if<T: 'static>(
        mut self,
        make: impl Fn(Carried<'_, T>) -> Option<M> + 'static,
    ) -> Self {
        self.transfer().drop.push(Acceptor::new(make));
        self
    }
}
