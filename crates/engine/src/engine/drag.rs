//! Drag and drop inside a page. Off screen there is no system to carry what is dragged: the
//! movements of the pointer are fed back to the page as a drag.

use crate::locks::lock;
use crate::mapping::input::{flags, mouse};
use crate::page::Page;
use cef::sys::cef_drag_operations_mask_t;
use cef::{DragData, DragOperationsMask, ImplBrowserHost};
use solstice_application::ports::engine::Modifiers;
use solstice_domain::geometry::Point;
use std::time::{Duration, Instant};

/// How long the page may take to answer a movement once the pointer is released.
const PATIENCE: Duration = Duration::from_secs(2);

pub(crate) struct Drag {
    data: DragData,
    allowed: DragOperationsMask,
    /// What the page would do with it at the current place.
    operation: DragOperationsMask,
    /// Movements the page has not answered yet.
    unanswered: u32,
    stage: Stage,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    /// Chromium does not accept a drag while it is still announcing it.
    Announced,
    Moving,
    Released {
        at: Point,
        held: u32,
        when: Instant,
    },
}

/// What remains to be done with something that was released.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ending {
    Wait,
    Drop,
    Leave,
}

impl Drag {
    pub(crate) fn new(data: DragData, allowed: DragOperationsMask) -> Self {
        let (operation, stage) = (nothing(), Stage::Announced);
        Self {
            data,
            allowed,
            operation,
            unanswered: 0,
            stage,
        }
    }

    /// Records what the page would do; tells whether it is anything at all.
    pub(crate) fn offer(&mut self, operation: DragOperationsMask) -> bool {
        self.operation = operation;
        self.unanswered = self.unanswered.saturating_sub(1);
        operation != nothing()
    }
}

/// Chromium throws the drop away unless it already knows that the page wants it, so the answer to
/// the last movement comes first.
fn ending(accepted: bool, unanswered: u32, waited: Duration) -> Ending {
    match (unanswered, accepted) {
        (0, true) => Ending::Drop,
        (0, false) => Ending::Leave,
        _ if waited >= PATIENCE => Ending::Leave,
        _ => Ending::Wait,
    }
}

fn nothing() -> DragOperationsMask {
    cef_drag_operations_mask_t::DRAG_OPERATION_NONE.into()
}

impl Page {
    /// Whether the pointer is carrying something.
    pub(crate) fn is_dragging(&self) -> bool {
        lock(&self.drag)
            .as_ref()
            .is_some_and(|drag| !matches!(drag.stage, Stage::Released { .. }))
    }

    pub(crate) fn drag_to(&self, position: Point, held: u32) {
        let Some(host) = self.host() else { return };
        let (mut entering, allowed) = {
            let mut drag = lock(&self.drag);
            let Some(drag) = drag.as_mut() else { return };
            let stage = std::mem::replace(&mut drag.stage, Stage::Moving);
            let entering = (stage == Stage::Announced).then(|| Clone::clone(&drag.data));
            // Entering is answered as well.
            drag.unanswered += if entering.is_some() { 2 } else { 1 };
            (entering, drag.allowed)
        };
        let event = mouse(position, held);
        if entering.is_some() {
            host.drag_target_drag_enter(entering.as_mut(), Some(&event), allowed);
        }
        host.drag_target_drag_over(Some(&event), allowed);
    }

    pub(crate) fn drop_here(&self, position: Point, held: u32) {
        self.drag_to(position, held);
        if let Some(drag) = lock(&self.drag).as_mut() {
            drag.stage = Stage::Released {
                at: position,
                held,
                when: Instant::now(),
            };
        }
    }

    pub(crate) fn abandon_drag(&self) {
        let position = lock(&self.view).pointer;
        if let Some(host) = self.host() {
            host.drag_target_drag_leave();
        }
        self.end_drag(position, nothing());
    }

    /// Starts what Chromium announced and ends what was released.
    pub(crate) fn advance_drag(&self, now: Instant) {
        let (stage, operation, unanswered) = match lock(&self.drag).as_ref() {
            Some(drag) => (drag.stage, drag.operation, drag.unanswered),
            None => return,
        };
        match stage {
            Stage::Announced => {
                let (position, buttons) = {
                    let view = lock(&self.view);
                    (view.pointer, view.buttons)
                };
                let held = flags(Modifiers::default(), buttons);
                if buttons.left {
                    self.drag_to(position, held);
                } else {
                    // A gesture so quick that it was over before Chromium noticed it.
                    self.drop_here(position, held);
                }
            }
            Stage::Moving => {}
            Stage::Released { at, held, when } => {
                let waited = now.saturating_duration_since(when);
                match ending(operation != nothing(), unanswered, waited) {
                    Ending::Wait => {}
                    Ending::Leave => self.abandon_drag(),
                    Ending::Drop => {
                        if let Some(host) = self.host() {
                            host.drag_target_drop(Some(&mouse(at, held)));
                        }
                        self.end_drag(at, operation);
                    }
                }
            }
        }
    }

    fn end_drag(&self, position: Point, operation: DragOperationsMask) {
        let ended = lock(&self.drag).take();
        drop(ended);
        if let Some(host) = self.host() {
            let place = mouse(position, 0);
            host.drag_source_ended_at(place.x, place.y, operation);
            host.drag_source_system_drag_ended();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drop_waits_for_the_answer_of_the_page() {
        assert_eq!(ending(false, 2, Duration::ZERO), Ending::Wait);
        assert_eq!(ending(true, 1, Duration::ZERO), Ending::Wait);
        assert_eq!(ending(true, 0, Duration::ZERO), Ending::Drop);
        assert_eq!(ending(false, 0, Duration::ZERO), Ending::Leave);
    }

    #[test]
    fn a_page_that_never_answers_does_not_keep_the_pointer_busy() {
        assert_eq!(ending(true, 1, PATIENCE), Ending::Leave);
    }
}
