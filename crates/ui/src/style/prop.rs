use super::{
    Align, Anchor, Direction, Edges, Family, Justify, Length, LineMode, ScrollAxis, Style,
    TextAlign,
};
use crate::input::Cursor;
use crate::scene::{Border, Color, Corners, Fill, Shadow};

/// One styling decision. Views use the methods of the style traits rather than this type.
#[derive(Clone, Debug, PartialEq)]
pub enum Prop {
    Direction(Direction),
    Wrap,
    GapX(f32),
    GapY(f32),
    AlignItems(Align),
    AlignLines(Align),
    Justify(Justify),
    AlignSelf(Align),
    Grow(f32),
    Shrink(f32),
    Basis(Length),
    Width(Length),
    Height(Length),
    MinWidth(Length),
    MinHeight(Length),
    MaxWidth(Length),
    MaxHeight(Length),
    AspectRatio(f32),
    Padding(Edges<Option<f32>>),
    Margin(Edges<Option<Length>>),
    Absolute,
    Inset(Edges<Option<Length>>),
    Clip,
    Scroll(ScrollAxis),
    Sticky,

    Fill(Fill),
    Corners(Corners),
    Border(Border),
    Shadow(Shadow),
    Backdrop(f32),
    Grain(f32),
    Opacity(f32),
    Scale(f32),
    Offset([f32; 2]),
    Origin([f32; 2]),
    Cursor(Cursor),
    Layer(i16),
    Anchor(Anchor),

    Color(Color),
    FontSize(f32),
    LineHeight(f32),
    Weight(u16),
    Family(Family),
    TextAlign(TextAlign),
    Lines(LineMode),
}

impl Style {
    pub(crate) fn apply(&mut self, prop: &Prop) {
        self.apply_layout(prop);
        self.apply_look(prop);
        self.apply_text(prop);
    }

    fn apply_layout(&mut self, prop: &Prop) {
        let layout = &mut self.layout;
        match prop {
            Prop::Direction(value) => layout.direction = *value,
            Prop::Wrap => layout.wrap = true,
            Prop::GapX(value) => layout.gap_x = *value,
            Prop::GapY(value) => layout.gap_y = *value,
            Prop::AlignItems(value) => layout.align_items = *value,
            Prop::AlignLines(value) => layout.align_lines = *value,
            Prop::Justify(value) => layout.justify = *value,
            Prop::AlignSelf(value) => layout.align_self = Some(*value),
            Prop::Grow(value) => layout.grow = *value,
            Prop::Shrink(value) => layout.shrink = *value,
            Prop::Basis(value) => layout.basis = *value,
            Prop::Width(value) => layout.width = *value,
            Prop::Height(value) => layout.height = *value,
            Prop::MinWidth(value) => layout.min_width = *value,
            Prop::MinHeight(value) => layout.min_height = *value,
            Prop::MaxWidth(value) => layout.max_width = *value,
            Prop::MaxHeight(value) => layout.max_height = *value,
            Prop::AspectRatio(value) => layout.aspect_ratio = Some(*value),
            Prop::Padding(edges) => merge(&mut layout.padding, *edges),
            Prop::Margin(edges) => merge(&mut layout.margin, *edges),
            Prop::Absolute => layout.absolute = true,
            Prop::Inset(edges) => merge(&mut layout.inset, *edges),
            Prop::Clip => layout.clip = true,
            Prop::Scroll(value) => {
                layout.clip = true;
                layout.scroll = Some(*value);
            }
            Prop::Sticky => layout.sticky = true,
            Prop::Anchor(_) => {
                layout.absolute = true;
                layout.anchored = true;
            }
            _ => {}
        }
    }

    fn apply_look(&mut self, prop: &Prop) {
        let look = &mut self.look;
        match prop {
            Prop::Fill(value) => look.fill = Some(value.clone()),
            Prop::Corners(value) => look.corners = *value,
            Prop::Border(value) => look.border = Some(*value),
            Prop::Shadow(value) => look.shadow = Some(*value),
            Prop::Backdrop(value) => look.backdrop = *value,
            Prop::Grain(value) => look.grain = *value,
            Prop::Opacity(value) => look.opacity = value.clamp(0.0, 1.0),
            Prop::Scale(value) => look.scale = *value,
            Prop::Offset(value) => look.offset = *value,
            Prop::Origin(value) => look.origin = *value,
            Prop::Cursor(value) => look.cursor = Some(*value),
            Prop::Layer(value) => look.layer = Some(*value),
            Prop::Anchor(value) => {
                look.anchor = Some(*value);
                look.layer = look.layer.or(Some(1));
            }
            _ => {}
        }
    }

    fn apply_text(&mut self, prop: &Prop) {
        let text = &mut self.text;
        match prop {
            Prop::Color(value) => text.color = *value,
            Prop::FontSize(value) => text.size = *value,
            Prop::LineHeight(value) => text.line_height = *value,
            Prop::Weight(value) => text.weight = *value,
            Prop::Family(value) => text.family = *value,
            Prop::TextAlign(value) => text.align = *value,
            Prop::Lines(value) => text.lines = *value,
            _ => {}
        }
    }
}

fn merge<T: Copy>(edges: &mut Edges<T>, change: Edges<Option<T>>) {
    let replace = |side: &mut T, value: Option<T>| {
        if let Some(value) = value {
            *side = value;
        }
    };
    replace(&mut edges.left, change.left);
    replace(&mut edges.top, change.top);
    replace(&mut edges.right, change.right);
    replace(&mut edges.bottom, change.bottom);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resolve(props: &[Prop]) -> Style {
        let mut style = Style::default();
        for prop in props {
            style.apply(prop);
        }
        style
    }

    #[test]
    fn a_later_side_only_replaces_that_side() {
        let left = Edges {
            left: Some(12.0),
            ..Edges::default()
        };
        let style = resolve(&[Prop::Padding(Edges::all(Some(4.0))), Prop::Padding(left)]);
        let expected = Edges {
            left: 12.0,
            ..Edges::all(4.0)
        };
        assert_eq!(style.layout.padding, expected);
    }

    #[test]
    fn opacity_stays_within_bounds() {
        let style = resolve(&[Prop::Opacity(3.0)]);
        assert!((style.look.opacity - 1.0).abs() < f32::EPSILON);
    }
}
