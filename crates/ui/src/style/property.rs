//! Style properties seen as numbers, so that a motion can go through the values in between.

use super::{Edges, Length, Style};
use crate::scene::{Border, Color, Corners, Fill, GradientStop, Shadow};

/// What a transition can animate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Property {
    Fill,
    Border,
    Shadow,
    Corners,
    Backdrop,
    Grain,
    Opacity,
    Scale,
    Offset,
    Width,
    Height,
    MinWidth,
    MinHeight,
    MaxWidth,
    MaxHeight,
    Basis,
    Grow,
    Gap,
    Padding,
    Margin,
    Inset,
    TextColor,
    TextSize,
    Weight,
}

impl Property {
    /// Those that depend on the light.
    pub(crate) const COLORS: [Self; 4] = [Self::Fill, Self::Border, Self::Shadow, Self::TextColor];

    const ALL: [Self; 24] = [
        Self::Fill,
        Self::Border,
        Self::Shadow,
        Self::Corners,
        Self::Backdrop,
        Self::Grain,
        Self::Opacity,
        Self::Scale,
        Self::Offset,
        Self::Width,
        Self::Height,
        Self::MinWidth,
        Self::MinHeight,
        Self::MaxWidth,
        Self::MaxHeight,
        Self::Basis,
        Self::Grow,
        Self::Gap,
        Self::Padding,
        Self::Margin,
        Self::Inset,
        Self::TextColor,
        Self::TextSize,
        Self::Weight,
    ];
}

/// A set of [`Property`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Properties(u32);

impl Properties {
    pub(crate) const EVERY: Self = Self(u32::MAX);

    pub(crate) fn contains(self, property: Property) -> bool {
        self.0 & (1 << property as u32) != 0
    }

    pub(crate) fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub(crate) fn and(self, others: Self) -> Self {
        Self(self.0 | others.0)
    }

    pub(crate) fn iter(self) -> impl Iterator<Item = Property> {
        let every = Property::ALL.into_iter();
        every.filter(move |property| self.contains(*property))
    }
}

impl FromIterator<Property> for Properties {
    fn from_iter<I: IntoIterator<Item = Property>>(properties: I) -> Self {
        let bits = properties.into_iter().map(|property| 1 << property as u32);
        Self(bits.fold(0, |set, bit| set | bit))
    }
}

/// Enough for a gradient of four stops and its angle.
pub(crate) const NUMBERS: usize = 21;

/// What the numbers stand for. Pixels and percents, for instance, have nothing in between.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Shape(u8);

/// The value of a property.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Numbers {
    pub shape: Shape,
    pub values: [f32; NUMBERS],
}

impl Numbers {
    /// The property as it is in `style`. `other` is the style at the other end of the motion: what
    /// is absent here appears where it is there, without colour.
    pub(crate) fn read(property: Property, style: &Style, other: &Style) -> Self {
        let (look, layout, text) = (&style.look, &style.layout, &style.text);
        match property {
            Property::Fill => read_fill(look.fill.as_ref(), other.look.fill.as_ref()),
            Property::Border => read_border(look.border, other.look.border),
            Property::Shadow => read_shadow(look.shadow, other.look.shadow),
            Property::Corners => Self::plain(look.corners.0),
            Property::Backdrop => Self::plain([look.backdrop]),
            Property::Grain => Self::plain([look.grain]),
            Property::Opacity => Self::plain([look.opacity]),
            Property::Scale => Self::plain([look.scale]),
            Property::Offset => Self::plain(look.offset),
            Property::Width => Self::lengths([layout.width]),
            Property::Height => Self::lengths([layout.height]),
            Property::MinWidth => Self::lengths([layout.min_width]),
            Property::MinHeight => Self::lengths([layout.min_height]),
            Property::MaxWidth => Self::lengths([layout.max_width]),
            Property::MaxHeight => Self::lengths([layout.max_height]),
            Property::Basis => Self::lengths([layout.basis]),
            Property::Grow => Self::plain([layout.grow]),
            Property::Gap => Self::plain([layout.gap_x, layout.gap_y]),
            Property::Padding => Self::plain(sides(layout.padding)),
            Property::Margin => Self::lengths(sides(layout.margin)),
            Property::Inset => Self::lengths(sides(layout.inset)),
            Property::TextColor => Self::plain(premultiplied(text.color)),
            Property::TextSize => Self::plain([text.size, text.line_height]),
            Property::Weight => Self::plain([f32::from(text.weight)]),
        }
    }

    pub(crate) fn write(&self, property: Property, style: &mut Style) {
        let (look, layout, text) = (&mut style.look, &mut style.layout, &mut style.text);
        let v = &self.values;
        match property {
            Property::Fill => look.fill = Some(self.fill()),
            Property::Border => {
                let (width, color) = (v[0], self.color(1));
                look.border = Some(Border { width, color });
            }
            Property::Shadow => look.shadow = Some(self.shadow()),
            Property::Corners => look.corners = Corners([v[0], v[1], v[2], v[3]]),
            Property::Backdrop => look.backdrop = v[0],
            Property::Grain => look.grain = v[0],
            Property::Opacity => look.opacity = v[0].clamp(0.0, 1.0),
            Property::Scale => look.scale = v[0],
            Property::Offset => look.offset = [v[0], v[1]],
            Property::Width => layout.width = self.length(0),
            Property::Height => layout.height = self.length(0),
            Property::MinWidth => layout.min_width = self.length(0),
            Property::MinHeight => layout.min_height = self.length(0),
            Property::MaxWidth => layout.max_width = self.length(0),
            Property::MaxHeight => layout.max_height = self.length(0),
            Property::Basis => layout.basis = self.length(0),
            Property::Grow => layout.grow = v[0].max(0.0),
            Property::Gap => [layout.gap_x, layout.gap_y] = [v[0], v[1]],
            Property::Padding => layout.padding = edges(|side| v[side].max(0.0)),
            Property::Margin => layout.margin = edges(|side| self.length(side)),
            Property::Inset => layout.inset = edges(|side| self.length(side)),
            Property::TextColor => text.color = self.color(0),
            Property::TextSize => [text.size, text.line_height] = [v[0], v[1]],
            // Each weight has its own shapes: a few of them are enough to see it move.
            Property::Weight => text.weight = (v[0] / 25.0).round() as u16 * 25,
        }
    }

    /// The same value, with the angle of a gradient counted so that it is less than half a turn
    /// away from another one.
    pub(crate) fn by_the_shortest_turn(
        mut self,
        property: Property,
        from: &[f32; NUMBERS],
    ) -> Self {
        let is_gradient = property == Property::Fill && self.shape.0 > 0;
        if is_gradient {
            let turns = ((from[0] - self.values[0]) / 360.0).round();
            self.values[0] += turns * 360.0;
        }
        self
    }

    fn plain<const N: usize>(numbers: [f32; N]) -> Self {
        Self::new(0, numbers)
    }

    fn new<const N: usize>(shape: u8, numbers: [f32; N]) -> Self {
        let mut values = [0.0; NUMBERS];
        values[..N].copy_from_slice(&numbers);
        Self {
            shape: Shape(shape),
            values,
        }
    }

    /// The shape holds the unit of each length, in two bits.
    fn lengths<const N: usize>(lengths: [Length; N]) -> Self {
        let mut units = 0;
        let mut numbers = [0.0; N];
        for (position, length) in lengths.into_iter().enumerate() {
            let (unit, number) = match length {
                Length::Auto => (0, 0.0),
                Length::Px(pixels) => (1, pixels),
                Length::Percent(percent) => (2, percent),
            };
            units |= unit << (2 * position);
            numbers[position] = number;
        }
        Self::new(units, numbers)
    }

    fn length(&self, position: usize) -> Length {
        let number = self.values[position];
        match self.shape.0 >> (2 * position) & 0b11 {
            0 => Length::Auto,
            1 => Length::Px(number),
            _ => Length::Percent(number),
        }
    }

    fn color(&self, from: usize) -> Color {
        let v = &self.values;
        let a = v[from + 3].clamp(0.0, 1.0);
        if a <= f32::EPSILON {
            return Color::TRANSPARENT;
        }
        let part = |i: usize| (v[from + i] / a).clamp(0.0, 1.0);
        Color {
            r: part(0),
            g: part(1),
            b: part(2),
            a,
        }
    }

    fn fill(&self) -> Fill {
        if self.shape.0 == 0 {
            return Fill::Solid(self.color(0));
        }
        let stops = (0..self.shape.0.into()).map(|stop| GradientStop {
            offset: self.values[1 + stop * 5],
            color: self.color(2 + stop * 5),
        });
        Fill::Linear {
            angle: self.values[0],
            stops: stops.collect(),
        }
    }

    fn shadow(&self) -> Shadow {
        let v = &self.values;
        Shadow {
            color: self.color(0),
            blur: v[4].max(0.0),
            spread: v[5],
            offset: [v[6], v[7]],
        }
    }
}

/// Blending colours multiplied by their alpha is what the eye expects: a red that vanishes stays
/// red, whatever the colour hidden in "transparent".
fn premultiplied(color: Color) -> [f32; 4] {
    let Color { r, g, b, a } = color;
    [r * a, g * a, b * a, a]
}

fn read_fill(fill: Option<&Fill>, other: Option<&Fill>) -> Numbers {
    let color = match fill {
        Some(Fill::Linear { angle, stops }) if stops.len() <= 4 => {
            return gradient(*angle, stops.iter().copied());
        }
        Some(Fill::Solid(color)) => *color,
        // More stops than the scene accepts.
        Some(Fill::Linear { stops, .. }) => stops[0].color,
        None => Color::TRANSPARENT,
    };
    match other {
        // A flat colour is a gradient like any other.
        Some(Fill::Linear { angle, stops }) if stops.len() <= 4 => gradient(
            *angle,
            stops.iter().map(|stop| GradientStop { color, ..*stop }),
        ),
        _ => Numbers::plain(premultiplied(color)),
    }
}

fn gradient(angle: f32, stops: impl Iterator<Item = GradientStop>) -> Numbers {
    let mut numbers = Numbers::plain([angle]);
    for (position, stop) in stops.enumerate() {
        numbers.shape.0 += 1;
        let from = 1 + position * 5;
        numbers.values[from] = stop.offset;
        numbers.values[from + 1..from + 5].copy_from_slice(&premultiplied(stop.color));
    }
    numbers
}

fn read_border(border: Option<Border>, other: Option<Border>) -> Numbers {
    let border = border.unwrap_or(Border {
        width: other.map_or(0.0, |border| border.width),
        color: Color::TRANSPARENT,
    });
    let [r, g, b, a] = premultiplied(border.color);
    Numbers::plain([border.width, r, g, b, a])
}

fn read_shadow(shadow: Option<Shadow>, other: Option<Shadow>) -> Numbers {
    let invisible = |shadow: Shadow| Shadow {
        color: Color::TRANSPARENT,
        ..shadow
    };
    let Some(shadow) = shadow.or(other.map(invisible)) else {
        return Numbers::plain([0.0; 8]);
    };
    let [red, green, blue, alpha] = premultiplied(shadow.color);
    let [x, y] = shadow.offset;
    Numbers::plain([red, green, blue, alpha, shadow.blur, shadow.spread, x, y])
}

fn sides<T>(edges: Edges<T>) -> [T; 4] {
    [edges.left, edges.top, edges.right, edges.bottom]
}

fn edges<T>(side: impl Fn(usize) -> T) -> Edges<T> {
    Edges {
        left: side(0),
        top: side(1),
        right: side(2),
        bottom: side(3),
    }
}

#[cfg(test)]
mod tests;
