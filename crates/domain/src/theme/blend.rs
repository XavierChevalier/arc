//! From one palette to another, while a finger slides between two spaces.

use super::{Palette, Signals, TextColors};

impl Palette {
    /// The palette `t` of the way to `to`: exactly `self` at 0 and exactly `to` at 1, without a
    /// jump in between.
    ///
    /// Text stays readable all along between two palettes of the same scheme. From light to dark,
    /// text has to cross its background at some point.
    #[must_use]
    pub fn blend(&self, to: &Self, t: f32) -> Self {
        if t.is_nan() || t <= 0.0 {
            return *self;
        }
        if t >= 1.0 {
            return *to;
        }
        let blended = self.mixed(to, t);
        if self.scheme == to.scheme {
            blended.made_readable()
        } else {
            blended
        }
    }

    fn mixed(&self, to: &Self, t: f32) -> Self {
        Self {
            scheme: if t < 0.5 { self.scheme } else { to.scheme },
            sky: self.sky.blend(&to.sky, t),
            text: self.text.blend(to.text, t),
            surface: self.surface.blend(to.surface, t),
            hover: self.hover.blend(to.hover, t),
            pressed: self.pressed.blend(to.pressed, t),
            selected: self.selected.blend(to.selected, t),
            separator: self.separator.blend(to.separator, t),
            panel: self.panel.mix(to.panel, t),
            accent: self.accent.mix(to.accent, t),
            on_accent: self.on_accent.mix(to.on_accent, t),
            signals: self.signals.blend(to.signals, t),
        }
    }
}

impl TextColors {
    fn blend(self, to: Self, t: f32) -> Self {
        Self {
            primary: self.primary.mix(to.primary, t),
            secondary: self.secondary.mix(to.secondary, t),
            disabled: self.disabled.mix(to.disabled, t),
        }
    }
}

impl Signals {
    fn blend(self, to: Self, t: f32) -> Self {
        Self {
            info: self.info.mix(to.info, t),
            success: self.success.mix(to.success, t),
            warning: self.warning.mix(to.warning, t),
            danger: self.danger.mix(to.danger, t),
        }
    }
}
