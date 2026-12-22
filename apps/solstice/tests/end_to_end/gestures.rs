//! What a person does with a mouse and a keyboard.

use crate::elements::{Query, button};
use crate::session::Session;
use solstice_domain::geometry::Rect;
use solstice_ui::Point;
use solstice_ui::input::{Input, Key, KeyInput, Modifiers, NativeKey, PointerButton};

impl Session {
    pub(crate) fn input(&mut self, input: Input) {
        let window = self.window_id();
        self.browser.input(window, input);
    }

    /// Moves the pointer there, and lets the interface notice.
    pub(crate) fn point_at(&mut self, x: f32, y: f32) {
        self.pointer = Point::new(x, y);
        self.input(Input::PointerMoved(self.pointer));
        self.step();
    }

    pub(crate) fn hover(&mut self, query: impl Into<Query>) {
        let Rect {
            x,
            y,
            width,
            height,
        } = self.find(query).bounds;
        self.point_at(x + width / 2.0, y + height / 2.0);
    }

    pub(crate) fn press_button(&mut self, button: PointerButton) {
        self.input(Input::PointerPressed(button));
        self.input(Input::PointerReleased(button));
        self.step();
    }

    /// Clicks in the middle of an element, which must be the only one of its kind.
    pub(crate) fn click(&mut self, query: impl Into<Query>) {
        self.click_with(query, PointerButton::Primary);
    }

    pub(crate) fn click_with(&mut self, query: impl Into<Query>, button: PointerButton) {
        let query = query.into();
        self.hover(query.clone());
        // Pointing may move things, such as controls that appear on approach.
        self.hover(query);
        self.press_button(button);
    }

    /// Presses a button by its name.
    pub(crate) fn push(&mut self, name: &str) {
        self.click(button(name));
    }

    pub(crate) fn press(&mut self, modifiers: Modifiers, key: impl Into<Key>) {
        let key = key_input(modifiers, key.into());
        self.input(Input::ModifiersChanged(modifiers));
        self.input(Input::KeyDown(key.clone()));
        self.input(Input::KeyUp(key));
        self.input(Input::ModifiersChanged(Modifiers::NONE));
        self.step();
    }

    pub(crate) fn press_key(&mut self, key: impl Into<Key>) {
        self.press(Modifiers::NONE, key);
    }

    pub(crate) fn type_text(&mut self, text: &str) {
        for character in text.chars() {
            let key = match character {
                ' ' => Key::Space,
                character => Key::from(character),
            };
            self.press_key(key);
        }
    }
}

fn key_input(modifiers: Modifiers, key: Key) -> KeyInput {
    let native = NativeKey {
        virtual_key: virtual_key(&key),
        scan_code: 0,
    };
    KeyInput {
        native,
        ..KeyInput::new((modifiers, key))
    }
}

/// The number Chromium knows a key by.
fn virtual_key(key: &Key) -> u16 {
    match key {
        Key::Backspace => 8,
        Key::Tab => 9,
        Key::Enter => 13,
        Key::Escape => 27,
        Key::Space => 32,
        Key::ArrowUp => 38,
        Key::ArrowDown => 40,
        Key::Character(text) => {
            let character = text.chars().next().unwrap_or_default();
            let letter = character.is_ascii_alphanumeric();
            if letter {
                character.to_ascii_uppercase() as u16
            } else {
                0
            }
        }
        _ => 0,
    }
}
