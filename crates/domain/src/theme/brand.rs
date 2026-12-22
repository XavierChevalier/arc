//! The colours of Solstice itself, as named in `docs/design.md`.

use super::Rgb;

/// Dark surfaces, text on light.
pub const INK: Rgb = Rgb::hex(0x16_17_2b);
/// Light surfaces, text on dark.
pub const FROST: Rgb = Rgb::hex(0xf4_f5_fa);
/// Accent, focus, selection.
pub const EMBER: Rgb = Rgb::hex(0xff_8a_5c);
/// Highlights, warnings.
pub const DAWN: Rgb = Rgb::hex(0xff_c2_7a);
/// Links, information.
pub const DUSK: Rgb = Rgb::hex(0x6c_5c_e0);
/// Success, secure connection.
pub const TIDE: Rgb = Rgb::hex(0x2f_9e_8f);
/// Errors, destructive actions.
pub const ROSE: Rgb = Rgb::hex(0xe5_56_6d);
