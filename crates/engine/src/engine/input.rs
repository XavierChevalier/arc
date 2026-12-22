use crate::devtools::{Command, Session};
use crate::locks::lock;
use crate::mapping::editing;
use crate::mapping::input::{Press, flags, mouse, precise_wheel, press, set_held, whole_pixels};
use crate::mapping::keys::stroke;
use crate::mapping::text::utf16_offset;
use crate::page::Page;
use cef::{CefString, CompositionUnderline, ImplBrowser, ImplBrowserHost, MouseButtonType, Range};
use solstice_application::ports::engine::{Button, KeyInput, Modifiers, PageInput};
use solstice_domain::geometry::Point;
use solstice_domain::shortcuts::Platform;
use std::sync::Arc;
use std::time::Instant;

const PLATFORM: Platform = if cfg!(target_os = "macos") {
    Platform::MacOs
} else {
    Platform::Linux
};
const ESCAPE: u16 = 0x1b;
/// Tells Chromium to compose at the current selection.
const HERE: Range = Range {
    from: u32::MAX,
    to: u32::MAX,
};

impl Page {
    pub(crate) fn input(self: &Arc<Self>, input: PageInput) {
        match input {
            PageInput::PointerMoved {
                position,
                modifiers,
                buttons,
            } => {
                {
                    let mut view = lock(&self.view);
                    view.pointer = position;
                    view.buttons = buttons;
                }
                self.pointer_moved(position, flags(modifiers, buttons));
            }
            PageInput::PointerLeft => self.pointer_left(),
            PageInput::PointerPressed {
                position,
                button,
                clicks,
                modifiers,
            } => {
                self.pressed(position, button, clicks, modifiers);
            }
            PageInput::PointerReleased {
                position,
                button,
                clicks,
                modifiers,
            } => {
                self.released(position, button, clicks, modifiers);
            }
            PageInput::Wheel {
                position,
                delta,
                precise,
                modifiers,
            } => {
                self.wheel(position, delta, precise, modifiers);
            }
            PageInput::FingersResting(resting) => {
                let turn = lock(&self.view).turning.rest(resting);
                self.turn(turn);
            }
            PageInput::Key(key) => self.key(&key),
            PageInput::DropFiles { position, paths } => self.drop_files(position, &paths),
            PageInput::Compose { text, cursor } => self.compose(&text, cursor),
            PageInput::Commit { text } => {
                if let Some(host) = self.host() {
                    host.ime_commit_text(Some(&text.as_str().into()), Some(&HERE), 0);
                }
                lock(&self.view).composition = None;
            }
        }
    }

    fn pointer_moved(&self, position: Point, held: u32) {
        if self.is_dragging() {
            self.drag_to(position, held);
        } else if let Some(host) = self.host() {
            host.send_mouse_move_event(Some(&mouse(position, held)), 0);
        }
    }

    fn pointer_left(&self) {
        // While something is dragged the pointer may come back.
        if self.is_dragging() {
            return;
        }
        let position = lock(&self.view).pointer;
        if let Some(host) = self.host() {
            host.send_mouse_move_event(Some(&mouse(position, 0)), 1);
        }
    }

    fn pressed(&self, position: Point, button: Button, clicks: u8, modifiers: Modifiers) {
        lock(&self.visit).touched(Instant::now());
        let held = self.hold(position, button, true, modifiers);
        // Going back happens when the button is released, like for a click.
        if let Press::Click(kind) = press(button) {
            self.click(position, held, kind, false, clicks);
        }
    }

    fn released(&self, position: Point, button: Button, clicks: u8, modifiers: Modifiers) {
        let held = self.hold(position, button, false, modifiers);
        if self.is_dragging() && button == Button::Left {
            self.drop_here(position, held);
            return;
        }
        match press(button) {
            Press::Click(kind) => self.click(position, held, kind, true, clicks),
            Press::Back => self.go(-1),
            Press::Forward => self.go(1),
        }
    }

    /// Records a button and gives the flags of the event.
    fn hold(&self, position: Point, button: Button, held: bool, modifiers: Modifiers) -> u32 {
        let mut view = lock(&self.view);
        view.pointer = position;
        set_held(&mut view.buttons, button, held);
        flags(modifiers, view.buttons)
    }

    fn click(&self, position: Point, held: u32, kind: MouseButtonType, up: bool, clicks: u8) {
        if let Some(host) = self.host() {
            let clicks = i32::from(clicks.clamp(1, 3));
            let event = mouse(position, held);
            host.send_mouse_click_event(Some(&event), kind, crate::strings::int(up), clicks);
        }
    }

    /// Follows two fingers that went sideways, if they mean anything.
    pub(crate) fn turn(&self, direction: Option<i8>) {
        if let Some(direction) = direction {
            self.go(direction);
        }
    }

    pub(crate) fn go(&self, direction: i8) {
        let Some(browser) = self.browser() else {
            return;
        };
        let back = direction < 0;
        let possible = if back {
            browser.can_go_back()
        } else {
            browser.can_go_forward()
        };
        if possible == 0 || back && self.is_newly_arrived() {
            return;
        }
        lock(&self.visit).wish(None);
        if back {
            browser.go_back();
        } else {
            browser.go_forward();
        }
    }

    fn wheel(&self, position: Point, delta: Point, precise: bool, modifiers: Modifiers) {
        let Some(host) = self.host() else { return };
        if modifiers.control {
            self.watch_zoom();
        }
        let (x, y, held) = {
            let mut view = lock(&self.view);
            if precise && !view.turning.travel(delta) {
                return;
            }
            let (x, rest_x) = whole_pixels(view.wheel_rest.x + delta.x);
            let (y, rest_y) = whole_pixels(view.wheel_rest.y + delta.y);
            view.wheel_rest = Point::new(rest_x, rest_y);
            (x, y, flags(modifiers, view.buttons))
        };
        if (x, y) != (0, 0) {
            let held = if precise {
                held | precise_wheel()
            } else {
                held
            };
            host.send_mouse_wheel_event(Some(&mouse(position, held)), x, y);
        }
    }

    fn key(self: &Arc<Self>, key: &KeyInput) {
        if key.pressed && key.virtual_key == ESCAPE && self.is_dragging() {
            self.abandon_drag();
            return;
        }
        if key.pressed && key.virtual_key != ESCAPE {
            lock(&self.visit).touched(Instant::now());
        }
        if let Some(command) = editing::command(key, PLATFORM) {
            let command = Command::new("Input.dispatchKeyEvent", command);
            return self.tell(&Session::Page, &command);
        }
        let Some(host) = self.host() else { return };
        let stroke = stroke(key, PLATFORM);
        if let Some(foreign) = stroke.foreign
            && self.strike(foreign)
        {
            return;
        }
        for event in &stroke.events {
            host.send_key_event(Some(event));
        }
        if let Some(text) = stroke.insert {
            host.ime_commit_text(Some(&text.as_str().into()), Some(&HERE), 0);
        }
    }

    fn compose(&self, text: &str, cursor: Option<(usize, usize)>) {
        let Some(host) = self.host() else { return };
        if text.is_empty() {
            host.ime_cancel_composition();
            lock(&self.view).composition = None;
            return;
        }
        let end = utf16_offset(text, text.len());
        let selection = cursor.map_or(Range { from: end, to: end }, |(from, to)| Range {
            from: utf16_offset(text, from),
            to: utf16_offset(text, to),
        });
        let underline = CompositionUnderline {
            range: Range { from: 0, to: end },
            ..CompositionUnderline::default()
        };
        host.ime_set_composition(
            Some(&CefString::from(text)),
            Some(&[underline]),
            Some(&HERE),
            Some(&selection),
        );
    }
}
