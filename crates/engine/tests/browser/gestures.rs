//! What a person does with a mouse and a keyboard.

use crate::session::{Outcome, Session};
use solstice_application::ports::engine::{
    Button, Buttons, EngineEvent, KeyInput, Modifiers, PageInput,
};
use solstice_domain::geometry::Point;
use solstice_domain::ids::TabId;

impl Session {
    pub(crate) fn point_at(&mut self, tab: TabId, x: f32, y: f32) {
        let (position, buttons) = (Point::new(x, y), Buttons::default());
        let modifiers = Modifiers::default();
        self.input(
            tab,
            PageInput::PointerMoved {
                position,
                modifiers,
                buttons,
            },
        );
    }

    /// Points at a link until the page knows it. A frame drawn by another process is on screen a
    /// little before Chromium sends it what happens there.
    pub(crate) fn reach_link(&mut self, tab: TabId, x: f32, y: f32) -> Outcome {
        let mut aside = 0.0;
        self.wait("a link under the pointer", |session| {
            aside = 1.0 - aside;
            session.point_at(tab, x + aside, y);
            let known = session.events.iter().any(|event| {
                matches!(event, EngineEvent::LinkHovered { tab: of, url: Some(_) } if *of == tab)
            });
            known.then_some(())
        })
    }

    pub(crate) fn click(&mut self, tab: TabId, x: f32, y: f32) {
        self.click_with(tab, x, y, Button::Left, Modifiers::default());
    }

    pub(crate) fn click_with(
        &mut self,
        tab: TabId,
        x: f32,
        y: f32,
        button: Button,
        modifiers: Modifiers,
    ) {
        let position = Point::new(x, y);
        let clicks = 1;
        self.input(
            tab,
            PageInput::PointerMoved {
                position,
                modifiers,
                buttons: Buttons::default(),
            },
        );
        self.input(
            tab,
            PageInput::PointerPressed {
                position,
                button,
                clicks,
                modifiers,
            },
        );
        self.input(
            tab,
            PageInput::PointerReleased {
                position,
                button,
                clicks,
                modifiers,
            },
        );
    }

    pub(crate) fn press(
        &mut self,
        tab: TabId,
        virtual_key: u16,
        text: Option<&str>,
        modifiers: Modifiers,
    ) {
        for pressed in [true, false] {
            let key = KeyInput {
                pressed,
                repeat: false,
                virtual_key,
                native_key: 0,
                text: text.filter(|_| pressed).map(str::to_owned),
                written: None,
                modifiers,
            };
            self.input(tab, PageInput::Key(key));
        }
    }

    pub(crate) fn type_text(&mut self, tab: TabId, text: &str) {
        for character in text.chars() {
            let key = u16::from(u8::try_from(character.to_ascii_uppercase()).unwrap_or_default());
            self.press(tab, key, Some(&character.to_string()), Modifiers::default());
        }
    }
}
