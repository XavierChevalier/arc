//! What the user does with a window.

use super::Shell;
use crate::host::{Host, WindowInput};
use solstice_application::Command;
use solstice_application::event::{Event, WindowEvent};
use solstice_application::features::tabs::TabCommand;
use solstice_application::ports::engine::{Buttons, EngineRequest, PageInput};
use solstice_application::ports::system::ClipboardContent;
use solstice_domain::geometry::Point;
use solstice_domain::ids::{TabId, WindowId};
use solstice_domain::page::Disposition;
use solstice_domain::shortcuts::ids;
use solstice_platform::{AccessibilityRequest, page_button, page_key, page_modifiers};
use solstice_ui::input::{Input, PointerButton};
use solstice_ui::{ClipboardRequest, Passthrough, Response, SurfaceEvent, geometry};
use std::path::PathBuf;

impl Shell {
    /// Something happened to a window.
    pub fn input(&mut self, host: &mut dyn Host, id: WindowId, input: WindowInput) {
        match input {
            WindowInput::Input(Input::PointerMoved(position)) => {
                // Mice speak up to a thousand times per second; the last word is enough.
                if let Some(view) = self.windows.get_mut(&id) {
                    view.pointer = Some(position);
                    view.has_moved = true;
                }
                return;
            }
            WindowInput::Input(input) => {
                self.tell_move(host, id);
                self.hear_input(host, id, input);
            }
            WindowInput::Resized { size, scale } => {
                self.tell_core(host, id, WindowEvent::Resized { size, scale });
            }
            WindowInput::Placed(placement) => {
                self.tell_core(host, id, WindowEvent::Placed(placement));
            }
            WindowInput::CloseRequested => self.tell_core(host, id, WindowEvent::CloseRequested),
            WindowInput::Covered(covered) => {
                if let Some(view) = self.windows.get_mut(&id) {
                    view.is_covered = covered;
                    view.is_unseen = false;
                    view.is_unpainted = true;
                }
                self.tell_core(host, id, WindowEvent::Covered(covered));
            }
            WindowInput::Refresh { hertz } => self.follow_screen(id, hertz),
            WindowInput::Accessibility(request) => self.assist(host, id, &request),
        }
        self.settle(host);
    }

    /// Pages are painted at the rate of the fastest screen, windows each at that of their own.
    fn follow_screen(&mut self, id: WindowId, hertz: f64) {
        if !hertz.is_finite() || hertz < 1.0 {
            return;
        }
        if let Some(view) = self.windows.get_mut(&id) {
            view.interval = 1_000.0 / hertz;
        }
        let intervals = self.windows.values().map(|view| view.interval);
        let known = intervals.filter(|interval| *interval > 0.0);
        let shortest = known.fold(f64::INFINITY, f64::min);
        let rate = (1_000.0 / shortest).round() as u32;
        if rate > 0 {
            self.engine.set_frame_rate(rate);
        }
    }

    pub(super) fn tell_core(&mut self, host: &mut dyn Host, id: WindowId, event: WindowEvent) {
        self.dispatch(host, Event::Window(id, event));
    }

    fn hear_input(&mut self, host: &mut dyn Host, id: WindowId, input: Input) {
        match input {
            Input::KeyDown(key) => self.key_down(host, id, key),
            Input::ModifiersChanged(modifiers) => self.modifiers_changed(host, id, modifiers),
            Input::PointerPressed(PointerButton::Back) => self.act(host, id, ids::BACK),
            Input::PointerPressed(PointerButton::Forward) => self.act(host, id, ids::FORWARD),
            Input::PointerReleased(PointerButton::Back | PointerButton::Forward) => {}
            Input::PointerPressed(_) => {
                if let Some(view) = self.windows.get_mut(&id) {
                    view.buttons_held = view.buttons_held.saturating_add(1);
                }
                self.forward(host, id, input);
            }
            Input::PointerReleased(_) => {
                if let Some(view) = self.windows.get_mut(&id) {
                    view.buttons_held = view.buttons_held.saturating_sub(1);
                    view.grip = None;
                }
                self.forward(host, id, input);
                self.peek(host, id);
            }
            Input::PointerLeft => {
                if let Some(view) = self.windows.get_mut(&id) {
                    view.pointer = None;
                }
                self.forward(host, id, input);
                self.peek(host, id);
            }
            Input::WindowFocused(focused) => {
                self.forward(host, id, input);
                self.tell_core(host, id, WindowEvent::Focused(focused));
                if !focused {
                    self.abandon_switcher(host, id);
                }
            }
            Input::FilesDropped(paths) => self.files_dropped(host, id, &paths),
            input => {
                self.forward(host, id, input);
            }
        }
    }

    fn act(&mut self, host: &mut dyn Host, id: WindowId, action: &'static str) {
        self.dispatch(host, Event::Command(id, Command::Action(action)));
    }

    /// Files nobody wants are opened, as they would be from the file manager.
    fn files_dropped(&mut self, host: &mut dyn Host, id: WindowId, paths: &[PathBuf]) {
        if self.forward(host, id, Input::FilesDropped(paths.to_vec())) {
            return;
        }
        let here = PathBuf::new();
        let names = paths.iter().filter_map(|path| path.to_str());
        for url in solstice_platform::command_line_addresses(names, &here) {
            let disposition = Disposition::NewTab;
            let command = TabCommand::Open { url, disposition };
            self.dispatch(host, Event::Command(id, command.into()));
        }
    }

    pub(super) fn tell_moves(&mut self, host: &mut dyn Host) {
        let moved = self.windows.iter().filter(|(_, view)| view.has_moved);
        let moved: Vec<_> = moved.map(|(id, _)| *id).collect();
        for id in moved {
            self.tell_move(host, id);
        }
    }

    /// Gives the toolkit the last position of the pointer.
    pub(super) fn tell_move(&mut self, host: &mut dyn Host, id: WindowId) {
        let Some(view) = self.windows.get_mut(&id).filter(|view| view.has_moved) else {
            return;
        };
        view.has_moved = false;
        if let Some(position) = view.pointer {
            self.pull(host, id);
            self.forward(host, id, Input::PointerMoved(position));
            self.peek(host, id);
        }
    }

    /// Gives an input to the toolkit. Returns whether somebody made use of it.
    pub(super) fn forward(&mut self, host: &mut dyn Host, id: WindowId, input: Input) -> bool {
        let now = host.time();
        let Some(view) = self.windows.get_mut(&id) else {
            return false;
        };
        let response = view.ui.handle(input, now);
        self.follow(host, id, response)
    }

    pub(super) fn follow(
        &mut self,
        host: &mut dyn Host,
        id: WindowId,
        response: Response<Command>,
    ) -> bool {
        if let Some(view) = self.windows.get_mut(&id) {
            view.cursor = response.cursor;
            view.wake = view.wake.or_sooner(response.wake);
        }
        // Pages first: input takes the shortest way to them.
        self.pass_to_pages(response.passthrough);
        for request in response.clipboard {
            self.use_clipboard(host, id, request);
        }
        self.run(host, id, response.messages);
        response.consumed
    }

    pub(super) fn run(&mut self, host: &mut dyn Host, id: WindowId, commands: Vec<Command>) {
        for command in commands {
            self.dispatch(host, Event::Command(id, command));
        }
    }

    fn use_clipboard(&mut self, host: &mut dyn Host, id: WindowId, request: ClipboardRequest) {
        let clipboard = &mut host.system().clipboard;
        match request {
            ClipboardRequest::Write(text) => {
                if let Err(error) = clipboard.write(ClipboardContent::Text(text)) {
                    tracing::warn!(%error, "nothing was copied");
                }
            }
            ClipboardRequest::Read => match clipboard.read_text() {
                Ok(Some(text)) => {
                    self.forward(host, id, Input::Paste(text));
                }
                Ok(None) => {}
                Err(error) => tracing::warn!(%error, "nothing was pasted"),
            },
        }
    }

    fn assist(&mut self, host: &mut dyn Host, id: WindowId, request: &AccessibilityRequest) {
        let Some(view) = self.windows.get_mut(&id) else {
            return;
        };
        match request {
            AccessibilityRequest::Tree => host.publish(id, &mut || view.describe()),
            AccessibilityRequest::Action(action) => {
                let response = view.ui.accessibility_action(action);
                self.follow(host, id, response);
            }
            AccessibilityRequest::Stop => {}
        }
    }

    pub(super) fn pass_to_pages(&mut self, passthrough: Vec<Passthrough>) {
        for Passthrough { surface, event } in passthrough {
            let tab = TabId(surface);
            if let SurfaceEvent::Focused(focused) = event {
                self.focused_page = focused.then_some(tab);
                self.ask_engine(EngineRequest::Focus { tab, focused });
            } else if let Some(input) = page_input(event) {
                self.schedule.stir_engine();
                self.engine.input(tab, input);
            }
        }
    }
}

fn page_input(event: SurfaceEvent) -> Option<PageInput> {
    Some(match event {
        SurfaceEvent::PointerMoved {
            position,
            modifiers,
            buttons,
        } => PageInput::PointerMoved {
            position: in_page(position),
            modifiers: page_modifiers(modifiers),
            buttons: Buttons {
                left: buttons.primary,
                middle: buttons.middle,
                right: buttons.secondary,
            },
        },
        SurfaceEvent::PointerLeft => PageInput::PointerLeft,
        SurfaceEvent::PointerPressed {
            position,
            button,
            clicks,
            modifiers,
        } => PageInput::PointerPressed {
            position: in_page(position),
            button: page_button(button),
            clicks,
            modifiers: page_modifiers(modifiers),
        },
        SurfaceEvent::PointerReleased {
            position,
            button,
            clicks,
            modifiers,
        } => PageInput::PointerReleased {
            position: in_page(position),
            button: page_button(button),
            clicks,
            modifiers: page_modifiers(modifiers),
        },
        SurfaceEvent::Wheel {
            position,
            delta,
            precise,
            modifiers,
        } => PageInput::Wheel {
            position: in_page(position),
            delta: in_page(delta),
            precise,
            modifiers: page_modifiers(modifiers),
        },
        SurfaceEvent::KeyDown(input) => PageInput::Key(page_key(&input, true)),
        SurfaceEvent::KeyUp(input) => PageInput::Key(page_key(&input, false)),
        SurfaceEvent::ImePreedit { text, cursor } => PageInput::Compose { text, cursor },
        SurfaceEvent::ImeCommit(text) => PageInput::Commit { text },
        SurfaceEvent::FilesDropped { paths, position } => PageInput::DropFiles {
            position: in_page(position),
            paths,
        },
        SurfaceEvent::Focused(_) => return None,
    })
}

const fn in_page(point: geometry::Point) -> Point {
    Point::new(point.x, point.y)
}
