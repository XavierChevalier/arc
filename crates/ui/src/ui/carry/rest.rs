//! Things held still over an element: folders open by themselves.

use super::{Carrying, transfer};
use crate::element::ElementId;
use crate::time::{Time, Wake};
use crate::tree::Index;
use crate::ui::Ui;
use crate::ui::response::Outcome;

/// The element that waits for the payload to stay.
#[derive(Clone, Copy, Debug)]
pub(super) struct Resting {
    id: ElementId,
    since: Time,
    told: bool,
}

impl<M: Clone + 'static> Ui<M> {
    /// The closest element around the pointer that wants to know. Moving over it does not start
    /// the wait again.
    pub(super) fn resting_place(
        &self,
        carrying: &Carrying<M>,
        below: Option<Index>,
    ) -> Option<Resting> {
        let mut path = below
            .into_iter()
            .flat_map(|index| self.tree.reach(index))
            .filter(|node| !node.flags.disabled);
        let waiting = path
            .find(|node| transfer(node).is_some_and(|t| t.rest_for(&*carrying.payload).is_some()));
        let id = waiting?.id;
        let known = carrying.resting.filter(|resting| resting.id == id);
        Some(known.unwrap_or(Resting {
            id,
            since: self.now,
            told: false,
        }))
    }

    /// Sends the message once the time has come, or asks to be woken up then.
    pub(super) fn tell_rested(&mut self, out: &mut Outcome<M>) {
        let Some(carrying) = &mut self.carrying else {
            return;
        };
        let Some(resting) = carrying.resting.as_mut().filter(|resting| !resting.told) else {
            return;
        };
        let transfer = self.tree.find(resting.id).and_then(transfer);
        let Some(rest) = transfer.and_then(|transfer| transfer.rest_for(&*carrying.payload)) else {
            return;
        };
        if self.now.since(resting.since) >= rest.millis {
            resting.told = true;
            out.messages.push(rest.message.clone());
        } else {
            let then = Wake::At(resting.since + rest.millis);
            self.scheduled = self.scheduled.or_sooner(then);
        }
    }
}
