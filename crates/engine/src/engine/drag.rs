//! Drag and drop inside a page. Off screen there is no system to carry what is dragged: the
//! movements of the pointer are fed back to the page as a drag. Files that come from another
//! application follow the same path, already released.

use crate::locks::lock;
use crate::mapping::input::{flags, mouse};
use crate::page::Page;
use cef::sys::cef_drag_operations_mask_t;
use cef::{
    CefString, DragData, DragOperationsMask, ImplBrowserHost, ImplDragData, drag_data_create,
};
use solstice_application::ports::engine::{Cursor, Modifiers};
use solstice_domain::geometry::Point;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// How long the page may take to answer a movement once the pointer is released.
const PATIENCE: Duration = Duration::from_secs(2);

pub(crate) struct Drag {
    source: Source,
    data: DragData,
    allowed: DragOperationsMask,
    /// What the page would do with it at the current place.
    operation: DragOperationsMask,
    /// Movements the page has not answered yet.
    unanswered: u32,
    stage: Stage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Source {
    /// The page, which wants to know how it ends.
    Page,
    AnotherApplication,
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
    pub(crate) fn of_page(data: DragData, allowed: DragOperationsMask) -> Self {
        Self::new(Source::Page, data, allowed)
    }

    fn of_files(paths: &[PathBuf]) -> Option<Self> {
        let data = drag_data_create()?;
        for path in paths.iter().filter_map(|path| path.to_str()) {
            data.add_file(Some(&CefString::from(path)), None);
        }
        if data.is_file() == 0 {
            return None;
        }
        // Whatever the page calls what it does with them.
        let allowed = cef_drag_operations_mask_t::DRAG_OPERATION_EVERY.into();
        Some(Self::new(Source::AnotherApplication, data, allowed))
    }

    fn new(source: Source, data: DragData, allowed: DragOperationsMask) -> Self {
        Self {
            source,
            data,
            allowed,
            operation: nothing(),
            unanswered: 0,
            stage: Stage::Announced,
        }
    }

    /// Records what the page would do, and gives the pointer that says it. The pointer stays as it
    /// is for what another application brings: it was released already.
    pub(crate) fn offer(&mut self, operation: DragOperationsMask) -> Option<Cursor> {
        self.operation = operation;
        self.unanswered = self.unanswered.saturating_sub(1);
        match self.source {
            Source::AnotherApplication => None,
            Source::Page if operation == nothing() => Some(Cursor::NotAllowed),
            Source::Page => Some(Cursor::Grabbing),
        }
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

    /// Lets go of files brought by another application.
    pub(crate) fn drop_files(&self, position: Point, paths: &[PathBuf]) {
        let Some(drag) = Drag::of_files(paths) else {
            return;
        };
        if lock(&self.drag).is_some() {
            self.abandon_drag();
        }
        lock(&self.visit).touched(Instant::now());
        *lock(&self.drag) = Some(drag);
        self.drop_here(position, 0);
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
        let is_own = ended.is_some_and(|drag| drag.source == Source::Page);
        if let Some(host) = self.host().filter(|_| is_own) {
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
