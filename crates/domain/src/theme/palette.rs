use super::brand::{DAWN, DUSK, EMBER, FROST, INK, ROSE, TIDE};
use super::oklab::lerp;
use super::{Backdrop, Rgb, Scheme, Sky, SpaceTheme, readable};

/// A translucent colour laid over whatever is below.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tint {
    pub color: Rgb,
    /// 0 (invisible) to 1 (opaque).
    pub alpha: f32,
}

/// Opaque on purpose: contrast is only a promise if the text does not depend on what is below.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextColors {
    pub primary: Rgb,
    pub secondary: Rgb,
    pub disabled: Rgb,
}

/// Colours with a meaning, readable on [`Palette::surface`] and [`Palette::panel`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Signals {
    pub info: Rgb,
    pub success: Rgb,
    pub warning: Rgb,
    pub danger: Rgb,
}

/// Every colour of the interface over a given sky.
///
/// Primary and secondary text have a contrast of at least 4.5:1, and disabled text 3:1, on every
/// point of the sky, bare or under any of the tints, and on the panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub scheme: Scheme,
    pub sky: Sky,
    pub text: TextColors,
    /// Fields and groups set into the sky.
    pub surface: Tint,
    pub hover: Tint,
    pub pressed: Tint,
    /// The raised surface of the selected row.
    pub selected: Tint,
    pub separator: Tint,
    /// Opaque background of what floats over pages: command bar, menus, dialogs.
    pub panel: Rgb,
    /// Ember, adjusted to be readable on the surface and the panel. Visible (3:1) on a selected
    /// row.
    pub accent: Rgb,
    /// Text on a control filled with the accent.
    pub on_accent: Rgb,
    pub signals: Signals,
}

/// Contrast wanted by WCAG, plus what sampling and 8-bit rounding may cost.
pub(super) const READABLE: f32 = 4.5 * 1.01;
pub(super) const VISIBLE: f32 = 3.0 * 1.01;

impl Tint {
    pub const fn new(color: Rgb, alpha: f32) -> Self {
        Self { color, alpha }
    }

    /// What the eye sees once the tint is painted over `below`, blended as in CSS.
    pub fn over(self, below: Rgb) -> Rgb {
        let channel =
            |top: u8, bottom: u8| lerp(f32::from(bottom), f32::from(top), self.alpha).round() as u8;
        Rgb::new(
            channel(self.color.r, below.r),
            channel(self.color.g, below.g),
            channel(self.color.b, below.b),
        )
    }

    pub(super) fn blend(self, to: Self, t: f32) -> Self {
        Self::new(self.color.mix(to.color, t), lerp(self.alpha, to.alpha, t))
    }
}

impl Palette {
    /// `inherited` is the scheme of the settings or of the system, used by themes that do not
    /// impose one. Themes that break the rules are normalised first.
    pub fn new(theme: &SpaceTheme, inherited: Scheme) -> Self {
        let theme = theme.clone().normalized();
        let scheme = theme.appearance.scheme(inherited);
        let sky = Sky::new(&theme, scheme);
        let mood = sky.stops[1];
        let (paper, contrast) = match scheme {
            Scheme::Light => (FROST, INK),
            Scheme::Dark => (INK, FROST),
        };
        let palette = Self {
            scheme,
            sky,
            text: TextColors {
                primary: contrast,
                secondary: contrast.mix(mood, 0.34),
                disabled: contrast.mix(mood, 0.56),
            },
            surface: Tint::new(paper, by_scheme(scheme, 0.62, 0.46)),
            hover: Tint::new(contrast, by_scheme(scheme, 0.05, 0.07)),
            pressed: Tint::new(contrast, by_scheme(scheme, 0.09, 0.04)),
            selected: Tint::new(FROST, by_scheme(scheme, 0.72, 0.12)),
            separator: Tint::new(contrast, by_scheme(scheme, 0.12, 0.14)),
            panel: paper.mix(mood, 0.08),
            accent: EMBER,
            on_accent: INK,
            signals: Signals {
                info: DUSK,
                success: TIDE,
                warning: DAWN,
                danger: ROSE,
            },
        };
        palette.made_readable()
    }

    /// Adjusts what is written so that it stands out from what is behind. Colours that already do
    /// are left alone, which keeps blends of two palettes continuous.
    pub(super) fn made_readable(mut self) -> Self {
        let anywhere = self.everywhere();
        let text = self.text;
        self.text = TextColors {
            primary: readable(text.primary, anywhere, READABLE),
            secondary: readable(text.secondary, anywhere, READABLE),
            disabled: readable(text.disabled, anywhere, VISIBLE),
        };
        let raised = self.sky.backdrop(|sky| self.selected.over(sky));
        let set_in = self
            .sky
            .backdrop(|sky| self.surface.over(sky))
            .and(self.panel.into());
        let on_surface = |color: Rgb| {
            let visible = readable(color, raised, VISIBLE);
            readable(visible, set_in, READABLE)
        };
        self.accent = on_surface(self.accent);
        let Signals {
            info,
            success,
            warning,
            danger,
        } = self.signals;
        self.signals = Signals {
            info: on_surface(info),
            success: on_surface(success),
            warning: on_surface(warning),
            danger: on_surface(danger),
        };
        self.on_accent = [INK, FROST]
            .into_iter()
            .max_by(|a, b| a.contrast(self.accent).total_cmp(&b.contrast(self.accent)))
            .map_or(INK, |text| readable(text, self.accent.into(), READABLE));
        self
    }

    /// The luminances of all that text may be written on.
    fn everywhere(&self) -> Backdrop {
        let tints = [self.surface, self.hover, self.pressed, self.selected];
        let bare = self.sky.backdrop(|sky| sky).and(self.panel.into());
        tints.into_iter().fold(bare, |all, tint| {
            all.and(self.sky.backdrop(|sky| tint.over(sky)))
                .and(self.sky.backdrop(|sky| tint.over(self.surface.over(sky))))
                .and(tint.over(self.panel).into())
        })
    }
}

fn by_scheme(scheme: Scheme, light: f32, dark: f32) -> f32 {
    match scheme {
        Scheme::Light => light,
        Scheme::Dark => dark,
    }
}

#[cfg(test)]
mod tests;
