/// A size along one axis.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Length {
    /// Decided by the content and the container.
    #[default]
    Auto,
    /// Logical pixels.
    Px(f32),
    /// Percentage of the container, 0 to 100.
    Percent(f32),
}

/// A share of the container, from 0 to 100.
pub const fn percent(value: f32) -> Length {
    Length::Percent(value)
}

impl From<f32> for Length {
    fn from(pixels: f32) -> Self {
        Self::Px(pixels)
    }
}

/// One value per side.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Edges<T> {
    pub left: T,
    pub top: T,
    pub right: T,
    pub bottom: T,
}

impl<T: Copy> Edges<T> {
    pub const fn all(value: T) -> Self {
        Self {
            left: value,
            top: value,
            right: value,
            bottom: value,
        }
    }
}
