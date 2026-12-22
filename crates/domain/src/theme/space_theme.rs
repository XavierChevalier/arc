use super::oklab::normalized_degrees;
use super::{PRESETS, Rgb};
use serde::{Deserialize, Serialize};

pub const MAX_COLORS: usize = 3;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Appearance {
    #[default]
    Auto,
    Light,
    Dark,
}

/// What is really shown once every "auto" has been resolved.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Scheme {
    #[default]
    Light,
    Dark,
}

impl Appearance {
    /// `inherited` decides when nothing was chosen here. Calls chain from the most specific
    /// choice to the system: `space.scheme(settings.scheme(system))`.
    #[must_use]
    pub fn scheme(self, inherited: Scheme) -> Scheme {
        match self {
            Self::Auto => inherited,
            Self::Light => Scheme::Light,
            Self::Dark => Scheme::Dark,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpaceTheme {
    /// One to three colours.
    pub colors: Vec<Rgb>,
    /// Direction of the gradient, in degrees.
    pub angle: f32,
    /// 0 (faint wash) to 1 (full colour).
    pub intensity: f32,
    /// 0 (smooth) to 1 (film grain).
    pub grain: f32,
    pub appearance: Appearance,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum InvalidTheme {
    #[error("a theme needs at least one colour")]
    NoColor,
    #[error("a theme has at most {MAX_COLORS} colours, this one has {0}")]
    TooManyColors(usize),
    #[error("the angle must be between 0 and 360 degrees")]
    Angle,
    #[error("the intensity must be between 0 and 1")]
    Intensity,
    #[error("the grain must be between 0 and 1")]
    Grain,
}

impl Default for SpaceTheme {
    fn default() -> Self {
        PRESETS[0].theme()
    }
}

impl SpaceTheme {
    /// Tells what is wrong with a theme that comes from outside, such as a shared file.
    pub fn validate(&self) -> Result<(), InvalidTheme> {
        let unit = 0.0..=1.0;
        match self.colors.len() {
            0 => Err(InvalidTheme::NoColor),
            count if count > MAX_COLORS => Err(InvalidTheme::TooManyColors(count)),
            _ if !(0.0..360.0).contains(&self.angle) => Err(InvalidTheme::Angle),
            _ if !unit.contains(&self.intensity) => Err(InvalidTheme::Intensity),
            _ if !unit.contains(&self.grain) => Err(InvalidTheme::Grain),
            _ => Ok(()),
        }
    }

    /// The nearest valid theme: extra colours are dropped, values are brought into range and
    /// anything unusable is replaced by the default.
    #[must_use]
    pub fn normalized(mut self) -> Self {
        let fallback = Self::default();
        self.colors.truncate(MAX_COLORS);
        if self.colors.is_empty() {
            self.colors = fallback.colors;
        }
        let finite = |value: f32, default: f32| if value.is_finite() { value } else { default };
        Self {
            colors: self.colors,
            angle: normalized_degrees(finite(self.angle, fallback.angle)),
            intensity: finite(self.intensity, fallback.intensity).clamp(0.0, 1.0),
            grain: finite(self.grain, fallback.grain).clamp(0.0, 1.0),
            appearance: self.appearance,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn valid() -> SpaceTheme {
        SpaceTheme {
            colors: vec![Rgb::hex(0x33_66_99)],
            angle: 90.0,
            intensity: 0.5,
            grain: 0.0,
            appearance: Appearance::Auto,
        }
    }

    #[test]
    fn a_choice_wins_over_what_it_inherits() {
        assert_eq!(Appearance::Dark.scheme(Scheme::Light), Scheme::Dark);
        assert_eq!(Appearance::Light.scheme(Scheme::Dark), Scheme::Light);
        assert_eq!(Appearance::Auto.scheme(Scheme::Dark), Scheme::Dark);
    }

    #[test]
    fn each_mistake_is_named() {
        let broken = |change: fn(&mut SpaceTheme)| {
            let mut theme = valid();
            change(&mut theme);
            theme.validate()
        };
        assert_eq!(broken(|_| ()), Ok(()));
        assert_eq!(broken(|t| t.colors.clear()), Err(InvalidTheme::NoColor));
        assert_eq!(
            broken(|t| t.colors = vec![Rgb::hex(0); 5]),
            Err(InvalidTheme::TooManyColors(5))
        );
        assert_eq!(broken(|t| t.angle = 360.0), Err(InvalidTheme::Angle));
        assert_eq!(broken(|t| t.intensity = 1.5), Err(InvalidTheme::Intensity));
        assert_eq!(broken(|t| t.grain = f32::NAN), Err(InvalidTheme::Grain));
    }

    #[test]
    fn a_full_turn_and_a_quarter_is_a_quarter_turn() {
        let theme = SpaceTheme {
            angle: 450.0,
            ..valid()
        };
        assert!((theme.normalized().angle - 90.0).abs() < f32::EPSILON);
    }

    proptest! {
        #[test]
        fn normalising_makes_any_theme_valid_and_leaves_valid_ones_alone(
            colors in prop::collection::vec(any::<(u8, u8, u8)>(), 0..6),
            angle in any::<f32>(),
            intensity in any::<f32>(),
            grain in any::<f32>(),
        ) {
            let theme = SpaceTheme {
                colors: colors.into_iter().map(|(r, g, b)| Rgb::new(r, g, b)).collect(),
                angle,
                intensity,
                grain,
                appearance: Appearance::Auto,
            };
            let normalized = theme.normalized();
            prop_assert_eq!(normalized.validate(), Ok(()));
            prop_assert_eq!(normalized.clone().normalized(), normalized);
        }
    }
}
