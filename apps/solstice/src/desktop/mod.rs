//! The browser on a real desktop: events of winit in, windows out.

mod graphics;
mod guest;
mod host;
mod icon;
mod window;

pub(crate) use host::Dialogs;
pub(crate) use icon::icon;

use crate::host::{System, SystemClock, WindowInput};
use crate::shell::Shell;
use guest::Guest;
use host::Desktop;
use solstice_domain::ids::WindowId;
use solstice_platform::{AccessibilityRequest, InstanceListener, Invitation, WindowControls as _};
use solstice_ui::{Input, Time, Wake};
use std::fmt;
use std::time::Instant;
use window::Verdict;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoopProxy};
use winit::window::WindowId as NativeId;

/// What other threads say to the loop.
#[derive(Debug)]
pub(crate) enum Signal {
    /// Somebody left a message.
    Wake,
    /// Chromium wants to work at this moment.
    Engine(Instant),
    Accessibility(WindowId, AccessibilityRequest),
    /// The system ends the session of the user.
    Leave,
}

/// Starts the browser, once windows can be opened.
type Start = Box<dyn FnOnce(&mut dyn crate::host::Host) -> std::io::Result<Shell>>;

pub(crate) struct Application {
    desktop: Desktop,
    start: Option<Start>,
    shell: Option<Shell>,
    /// Takes the addresses of later launches.
    listener: Option<InstanceListener>,
    failure: Option<String>,
}

impl fmt::Debug for Application {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Application")
            .field("desktop", &self.desktop)
            .finish_non_exhaustive()
    }
}

impl Application {
    pub(crate) fn new(
        system: System,
        dialogs: Dialogs,
        signals: EventLoopProxy<Signal>,
        icon: Option<Vec<u8>>,
        invitation: Invitation,
        start: Start,
    ) -> Self {
        let clock = SystemClock::new();
        Self {
            desktop: Desktop::new(clock, system, dialogs, signals, icon, invitation),
            start: Some(start),
            shell: None,
            listener: None,
            failure: None,
        }
    }

    /// Later launches are heard until this one begins to end.
    pub(crate) fn listens_with(&mut self, listener: Option<InstanceListener>) {
        self.listener = listener;
    }

    /// Why the browser stopped, when the user did not ask for it.
    pub(crate) fn failure(self) -> Option<String> {
        self.failure
    }

    fn tell(&mut self, event_loop: &ActiveEventLoop, id: WindowId, input: WindowInput) {
        if let Some(shell) = &mut self.shell {
            shell.input(&mut self.desktop.on(event_loop), id, input);
        }
    }

    /// What the windows have to say about themselves.
    fn tell_news(&mut self, event_loop: &ActiveEventLoop) {
        let now = self.desktop.clock.time();
        for (id, native) in &mut self.desktop.windows {
            let dropped = native.translator.finish();
            // They land where the pointer is, not where it was before they came.
            let landing = dropped.as_ref().and_then(|_| native.window.pointer());
            let dropped = landing.map(Input::PointerMoved).into_iter().chain(dropped);
            let news = dropped.map(WindowInput::Input).chain(native.take_news(now));
            self.desktop.news.extend(news.map(|input| (*id, input)));
        }
        let landed = self.desktop.guest.landed(&self.desktop.windows);
        self.desktop.news.extend(landed);
        while let Some((id, input)) = self.desktop.news.pop_front() {
            self.tell(event_loop, id, input);
        }
    }

    fn next(&self) -> Wake {
        let resting = self.desktop.windows.values();
        let resting = resting.filter_map(|native| native.rests_at).map(Wake::At);
        let shell = self.shell.as_ref().map_or(Wake::Idle, Shell::next_turn);
        resting.fold(shell, Wake::or_sooner)
    }

    fn wait(&self, event_loop: &ActiveEventLoop) {
        event_loop.set_control_flow(match self.next() {
            Wake::Idle => ControlFlow::Wait,
            Wake::Now => ControlFlow::Poll,
            Wake::At(at) => ControlFlow::WaitUntil(self.desktop.clock.moment(at)),
        });
    }

    fn window_changed(&mut self, id: WindowId, now: Time) {
        if let Some(native) = self.desktop.windows.get_mut(&id) {
            native.moved(now);
        }
    }

    fn window_came_back(&mut self, id: WindowId) -> Option<WindowInput> {
        self.desktop.windows.get_mut(&id)?.came_back()
    }

    fn resized(&mut self, event_loop: &ActiveEventLoop, id: WindowId) {
        let Some(native) = self.desktop.windows.get_mut(&id) else {
            return;
        };
        native.resized();
        let (size, scale) = native.size();
        self.tell(event_loop, id, WindowInput::Resized { size, scale });
    }
}

impl ApplicationHandler<Signal> for Application {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let Some(start) = self.start.take() else {
            return;
        };
        self.desktop.guest = Guest::new(event_loop, &self.desktop.signals);
        match start(&mut self.desktop.on(event_loop)) {
            Ok(shell) => self.shell = Some(shell),
            Err(error) => {
                self.failure = Some(error.to_string());
                event_loop.exit();
            }
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, signal: Signal) {
        match signal {
            // The turn that follows reads the messages.
            Signal::Wake => {}
            // What is open now is what comes back next time.
            Signal::Leave => self.desktop.has_quit = true,
            Signal::Engine(moment) => {
                let at = self.desktop.clock.at(moment);
                if let Some(shell) = &mut self.shell {
                    shell.engine_wants(at);
                }
            }
            Signal::Accessibility(id, request) => {
                self.tell(event_loop, id, WindowInput::Accessibility(request));
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, window: NativeId, event: WindowEvent) {
        let Some(id) = self.desktop.find(window) else {
            return;
        };
        let now = self.desktop.clock.time();
        let Some(native) = self.desktop.windows.get_mut(&id) else {
            return;
        };
        native.bridge.process(&native.window, &event);
        match native.hear(&event) {
            Some(Verdict::Input(input)) => self.tell(event_loop, id, WindowInput::Input(input)),
            Some(Verdict::Done) => return,
            None => {}
        }
        match event {
            WindowEvent::RedrawRequested => {
                if let Some(shell) = &mut self.shell {
                    shell.draw(&mut self.desktop.on(event_loop), id);
                }
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                self.resized(event_loop, id);
                self.window_changed(id, now);
            }
            WindowEvent::Moved(_) | WindowEvent::Focused(false) => self.window_changed(id, now),
            WindowEvent::Focused(true) => {
                self.desktop.focused(id);
                if let Some(back) = self.window_came_back(id) {
                    self.tell(event_loop, id, back);
                }
            }
            WindowEvent::Occluded(covered) => {
                if !covered {
                    let _ = self.window_came_back(id);
                }
                self.tell(event_loop, id, WindowInput::Covered(covered));
            }
            WindowEvent::CloseRequested => {
                self.tell(event_loop, id, WindowInput::CloseRequested);
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.tell_news(event_loop);
        if let Some(shell) = &mut self.shell {
            shell.turn(&mut self.desktop.on(event_loop));
            if self.desktop.windows.is_empty()
                && let Some(failure) = shell.failure()
            {
                self.failure = Some(failure.to_string());
                self.desktop.has_quit = true;
            }
        }
        if self.desktop.has_quit {
            event_loop.exit();
        } else {
            self.wait(event_loop);
        }
    }

    /// The last chance to save on macOS, where the loop may never return.
    fn exiting(&mut self, _: &ActiveEventLoop) {
        // An address taken from now on would be opened by nobody. A launch that finds no answer
        // waits for the end of this one, then takes its place.
        self.listener = None;
        // Windows disappear at once; saving may take a moment.
        self.desktop.windows.clear();
        if let Some(shell) = self.shell.take() {
            shell.finish();
        }
    }
}
