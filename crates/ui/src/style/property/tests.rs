use super::*;
use crate::style::{LayoutStyle, PaintStyle, Refinement, linear_gradient, percent};

fn style(refine: impl FnOnce(Refinement) -> Refinement) -> Style {
    let mut style = Style::default();
    for prop in &refine(Refinement::default()).0 {
        style.apply(prop);
    }
    style
}

fn rich() -> Style {
    let shadow = Shadow {
        color: Color::BLACK.alpha(0.5),
        blur: 8.0,
        spread: 1.0,
        offset: [0.0, 2.0],
    };
    let stops = [
        (0.0, Color::WHITE),
        (0.5, Color::BLACK),
        (1.0, Color::WHITE),
    ];
    style(|s| {
        s.fill(linear_gradient(45.0, stops))
            .border(2.0, Color::WHITE.alpha(0.5))
            .shadow(shadow)
            .radius(4.0)
            .size(20.0, percent(50.0))
            .margin_left(Length::Auto)
            .margin_top(percent(10.0))
            .margin_bottom(3.0)
            .padding_x(5.0)
    })
}

#[test]
fn a_property_survives_being_turned_into_numbers() {
    let original = rich();
    for property in Property::ALL {
        let numbers = Numbers::read(property, &original, &original);
        let mut copy = original.clone();
        numbers.write(property, &mut copy);
        assert_eq!(
            numbers,
            Numbers::read(property, &copy, &copy),
            "{property:?}"
        );
    }
    let mut copy = Style::default();
    for property in Property::ALL {
        Numbers::read(property, &original, &original).write(property, &mut copy);
    }
    assert_eq!(copy.layout, original.layout);
    assert_eq!(copy.look.fill, original.look.fill);
}

#[test]
fn a_fill_appears_in_its_own_colour() {
    let (bare, red) = (Style::default(), style(|s| s.fill(Color::hex(0xff_0000))));
    let from = Numbers::read(Property::Fill, &bare, &red);
    let to = Numbers::read(Property::Fill, &red, &bare);
    let mut halfway = to;
    for (value, from) in halfway.values.iter_mut().zip(from.values) {
        *value = f32::midpoint(*value, from);
    }
    let expected = Fill::Solid(Color::hex(0xff_0000).alpha(0.5));
    assert_eq!(halfway.fill(), expected);
}

#[test]
fn a_flat_colour_can_become_a_gradient() {
    let (flat, sky) = (style(|s| s.fill(Color::WHITE)), rich());
    let from = Numbers::read(Property::Fill, &flat, &sky);
    assert_eq!(from.shape, Numbers::read(Property::Fill, &sky, &flat).shape);
}

#[test]
fn units_that_differ_have_different_shapes() {
    let (pixels, share) = (style(|s| s.width(20.0)), style(|s| s.width(percent(20.0))));
    let of = |style| Numbers::read(Property::Width, style, style).shape;
    assert_ne!(of(&pixels), of(&share));
    assert_ne!(of(&pixels), of(&Style::default()));
}

#[test]
fn a_set_holds_what_was_put_in_it() {
    let set: Properties = [Property::Fill, Property::Weight].into_iter().collect();
    let found: Vec<Property> = set.iter().collect();
    assert_eq!(found, [Property::Fill, Property::Weight]);
    assert_eq!(Properties::EVERY.iter().count(), Property::ALL.len());
}
