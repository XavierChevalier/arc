//! Two sets of colours to look at the controls with. The application computes its own from the sky
//! of each space.

use crate::controls::{Colors, Tokens};
use crate::scene::Color;

/// Tokens and what they are made to be seen on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub name: &'static str,
    pub tokens: Tokens,
    pub backdrop: Color,
}

const INK: u32 = 0x16_172b;
const FROST: u32 = 0xf4_f5fa;

pub fn themes() -> [Theme; 2] {
    [
        Theme {
            name: "light",
            tokens: light(),
            backdrop: Color::hex(FROST),
        },
        Theme {
            name: "dark",
            tokens: dark(),
            backdrop: Color::hex(INK),
        },
    ]
}

/// Ink on Frost.
pub fn light() -> Tokens {
    let ink = Color::hex(INK);
    Tokens::new(Colors {
        text: ink,
        text_muted: Color::hex(0x55_576f),
        text_disabled: Color::hex(0x7c_7e93),
        surface: ink.alpha(0.06),
        hover: ink.alpha(0.06),
        pressed: ink.alpha(0.11),
        selected: Color::WHITE,
        separator: ink.alpha(0.13),
        panel: Color::WHITE,
        accent: Color::hex(0xb9_4a1c),
        on_accent: Color::WHITE,
        info: Color::hex(0x5a_49c9),
        success: Color::hex(0x1f_766a),
        warning: Color::hex(0x8a_5600),
        danger: Color::hex(0xbf_304a),
        scrim: ink.alpha(0.32),
        shadow: ink.alpha(0.22),
    })
}

/// Frost on Ink.
pub fn dark() -> Tokens {
    let frost = Color::hex(FROST);
    Tokens::new(Colors {
        text: frost,
        text_muted: Color::hex(0xad_afc8),
        text_disabled: Color::hex(0x80_83a3),
        surface: frost.alpha(0.07),
        hover: frost.alpha(0.07),
        pressed: frost.alpha(0.13),
        selected: frost.alpha(0.13),
        separator: frost.alpha(0.14),
        panel: Color::hex(0x24_2640),
        accent: Color::hex(0xff_8a5c),
        on_accent: Color::hex(INK),
        info: Color::hex(0xa9_9eff),
        success: Color::hex(0x57_c9b8),
        warning: Color::hex(0xff_c27a),
        danger: Color::hex(0xff_8a9c),
        scrim: Color::BLACK.alpha(0.5),
        shadow: Color::BLACK.alpha(0.45),
    })
}
