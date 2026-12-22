//! What winit leaves to us on Wayland. Elsewhere it does it all, and nothing happens here.

use super::Signal;
use super::window::DesktopWindow;
use crate::host::WindowInput;
use solstice_domain::ids::WindowId;
#[cfg(target_os = "linux")]
use solstice_ui::Input;
use std::collections::BTreeMap;
use winit::event_loop::{ActiveEventLoop, EventLoopProxy};
use winit::window::Window;

type Windows = BTreeMap<WindowId, DesktopWindow>;

#[derive(Debug, Default)]
pub(super) struct Guest {
    #[cfg(target_os = "linux")]
    wayland: Option<solstice_platform::WaylandGuest>,
}

#[cfg(target_os = "linux")]
impl Guest {
    pub(super) fn new(event_loop: &ActiveEventLoop, signals: &EventLoopProxy<Signal>) -> Self {
        let signals = signals.clone();
        let display = event_loop.owned_display_handle();
        let wake = move || {
            // Too late if the loop is over: there are no windows any more.
            let _ = signals.send_event(Signal::Wake);
        };
        Self {
            wayland: solstice_platform::WaylandGuest::new(display, wake),
        }
    }

    /// `token` is what the user's click gave us, elsewhere.
    pub(super) fn bring_forward(&self, window: &Window, token: Option<String>) {
        if let (Some(guest), Some(token)) = (&self.wayland, token) {
            guest.bring_forward(window, token);
        }
    }

    /// What landed on `windows` since the last call.
    pub(super) fn landed(&mut self, windows: &Windows) -> Vec<(WindowId, WindowInput)> {
        let Some(guest) = &mut self.wayland else {
            return Vec::new();
        };
        let mut news = Vec::new();
        for files in guest.dropped() {
            let owner = windows.iter().find(|(_, it)| files.are_on(&it.window));
            let Some((id, _)) = owner.filter(|_| !files.paths.is_empty()) else {
                continue;
            };
            // They land where the pointer is, not where it was before they came.
            let inputs = [
                Input::PointerMoved(files.place),
                Input::FilesDropped(files.paths),
            ];
            news.extend(inputs.map(|input| (*id, WindowInput::Input(input))));
        }
        news
    }
}

#[cfg(not(target_os = "linux"))]
impl Guest {
    pub(super) fn new(_: &ActiveEventLoop, _: &EventLoopProxy<Signal>) -> Self {
        Self::default()
    }

    #[expect(clippy::unused_self, reason = "used on Linux")]
    pub(super) fn bring_forward(&self, _: &Window, _: Option<String>) {}

    #[expect(clippy::unused_self, reason = "used on Linux")]
    pub(super) fn landed(&mut self, _: &Windows) -> Vec<(WindowId, WindowInput)> {
        Vec::new()
    }
}
