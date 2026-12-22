//! Windows are moved by their empty areas.

use super::Shell;
use crate::host::Host;
use solstice_application::effect::WindowRequest;
use solstice_domain::ids::WindowId;
use solstice_ui::Point;
use solstice_ui::input::{Input, PointerButton};

/// How far the pointer goes before the window follows, in logical pixels.
const SLACK: f32 = 4.0;
const OUTSIDE: Point = Point { x: -1.0, y: -1.0 };

impl Shell {
    /// The user holds the window. The system takes the pointer as soon as it is told, along with
    /// the second press of a double click: so it is told when the pointer goes somewhere.
    pub(super) fn grip(&mut self, id: WindowId) {
        if let Some(view) = self.windows.get_mut(&id)
            && view.buttons_held > 0
        {
            view.grip = view.pointer;
        }
    }

    /// Hands the window over to the system if the pointer pulls on it.
    pub(super) fn pull(&mut self, host: &mut dyn Host, id: WindowId) {
        let Some(view) = self.windows.get_mut(&id) else {
            return;
        };
        let (Some(grip), Some(pointer)) = (view.grip, view.pointer) else {
            return;
        };
        if grip.distance(pointer) < SLACK {
            return;
        }
        view.grip = None;
        view.buttons_held = 0;
        // Nobody will tell when the button is released, and this was not a click.
        let release = Input::PointerReleased(PointerButton::Primary);
        for input in [Input::PointerMoved(OUTSIDE), release] {
            self.forward(host, id, input);
        }
        if let Err(error) = host.window(id, WindowRequest::StartMoving) {
            tracing::warn!(%error, "a window does not move");
        }
    }
}
