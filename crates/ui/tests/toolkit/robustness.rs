//! What must hold whatever the view and whatever the user does.

use crate::support::RED;
use proptest::prelude::*;
use solstice_ui::prelude::*;
use solstice_ui::testing::Harness;
use solstice_ui::{Input, PointerButton, WheelDelta};
use std::collections::HashSet;

/// A small tree, described by plain data so that `proptest` can build and shrink it.
#[derive(Clone, Debug)]
struct Shape {
    look: Look,
    children: Vec<Shape>,
}

#[derive(Clone, Debug)]
struct Look {
    key: Option<u64>,
    vertical: bool,
    clip: bool,
    layer: Option<i16>,
    size: [Option<f32>; 2],
    grow: bool,
    spacing: [f32; 2],
    words: usize,
    font: f32,
    scale: f32,
}

fn look() -> impl Strategy<Value = Look> {
    let length = || prop::option::weighted(0.4, 0.0_f32..200.0);
    let structure = (
        prop::option::weighted(0.7, 0_u64..6),
        any::<bool>(),
        prop::bool::weighted(0.2),
        prop::option::weighted(0.1, 0_i16..4),
        any::<bool>(),
    );
    let measures = (
        [length(), length()],
        [0.0_f32..12.0, 0.0_f32..12.0],
        0_usize..12,
        prop::sample::select(vec![10.0_f32, 13.0, 20.0]),
        prop::sample::select(vec![1.0_f32, 1.0, 1.0, 0.5, 1.5]),
    );
    (structure, measures).prop_map(|(structure, measures)| {
        let (key, vertical, clip, layer, grow) = structure;
        let (size, spacing, words, font, scale) = measures;
        Look {
            key,
            vertical,
            clip,
            layer,
            size,
            grow,
            spacing,
            words,
            font,
            scale,
        }
    })
}

fn shape() -> impl Strategy<Value = Shape> {
    let leaf = look().prop_map(|look| Shape {
        look,
        children: Vec::new(),
    });
    leaf.prop_recursive(4, 24, 4, |inner| {
        (look(), prop::collection::vec(inner, 0..4))
            .prop_map(|(look, children)| Shape { look, children })
    })
}

impl Shape {
    fn count(&self) -> usize {
        1 + self.children.iter().map(Self::count).sum::<usize>()
    }

    /// Changes one property of one element, given by its position in the view.
    fn change(&mut self, position: &mut usize, property: u8, look: &Look) {
        if *position == 0 {
            self.look.change(property, look);
        }
        *position = position.wrapping_sub(1);
        for child in &mut self.children {
            child.change(position, property, look);
        }
    }
}

impl Look {
    /// Takes one property from `other`. The key stays, and the identity with it.
    fn change(&mut self, property: u8, other: &Self) {
        match property {
            0 => self.vertical = other.vertical,
            1 => self.clip = other.clip,
            2 => self.layer = other.layer,
            3 => self.size = other.size,
            4 => self.grow = other.grow,
            5 => self.spacing = other.spacing,
            6 => self.words = other.words,
            7 => self.font = other.font,
            _ => self.scale = other.scale,
        }
    }
}

/// Messages name the element by a number taken in the order of the view.
#[derive(Clone, Copy, Debug)]
enum Msg {
    Enter(u32),
    Leave(u32),
    Click(u32),
    Drag(u32, DragPhase),
}

fn view(shape: &Shape, count: &mut u32) -> Element<Msg> {
    *count += 1;
    let id = *count;
    let (look, [width, height]) = (&shape.look, shape.look.size);
    let element = if shape.children.is_empty() && look.words > 0 {
        text("word ".repeat(look.words))
    } else if look.vertical {
        column()
    } else {
        row()
    };
    let children = shape.children.iter();
    let children: Vec<_> = children.map(|child| view(child, count)).collect();
    element
        .fill(RED)
        .gap(look.spacing[0])
        .padding(look.spacing[1])
        .font(look.font, look.font * 1.5)
        .scale(look.scale)
        .when_some(look.key, |element, key| element.key(("shape", key)))
        .when_some(width, LayoutStyle::width)
        .when_some(height, LayoutStyle::height)
        .when_some(look.layer, PaintStyle::layer)
        .when(look.grow, |element| element.grow(1.0))
        .when(look.clip, LayoutStyle::clip)
        .when(id.is_multiple_of(3), |element| {
            element.on_drag(move |drag| Msg::Drag(id, drag.phase))
        })
        .when_hovered(|s| s.padding(3.0))
        .on_hover(Msg::Enter(id), Msg::Leave(id))
        .on_click(Msg::Click(id))
        .children(children)
}

fn screen(shape: Shape) -> Harness<Shape, Msg> {
    Harness::new(shape, |shape: &Shape| view(shape, &mut 0)).size(320.0, 240.0)
}

fn input() -> impl Strategy<Value = Input> {
    let button = prop::sample::select(vec![
        PointerButton::Primary,
        PointerButton::Middle,
        PointerButton::Secondary,
    ]);
    let key = prop::sample::select(vec![Key::Tab, Key::Enter, Key::Escape, Key::Space]);
    let key = key.prop_map(solstice_ui::KeyInput::new);
    prop_oneof![
        5 => (-20.0_f32..340.0, -20.0_f32..260.0)
            .prop_map(|(x, y)| Input::PointerMoved(Point::new(x, y))),
        2 => button.clone().prop_map(Input::PointerPressed),
        2 => button.prop_map(Input::PointerReleased),
        1 => Just(Input::PointerLeft),
        1 => any::<bool>().prop_map(Input::FingersResting),
        1 => Just(Input::Wheel(WheelDelta::Lines { x: 0.0, y: 1.0 })),
        1 => key.prop_map(Input::KeyDown),
        1 => any::<bool>().prop_map(Input::WindowFocused),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    #[test]
    fn a_view_looks_the_same_whatever_was_shown_before(
        before in shape(),
        position in any::<prop::sample::Index>(),
        property in 0_u8..9,
        change in look(),
        other in prop::option::weighted(0.3, shape()),
    ) {
        let after = other.unwrap_or_else(|| {
            let mut after = before.clone();
            after.change(&mut position.index(before.count()), property, &change);
            after
        });
        let mut updated = screen(before);
        updated.set(|shape| *shape = after.clone());
        let fresh = screen(after);
        prop_assert_eq!(updated.dump_layout(), fresh.dump_layout());
        prop_assert_eq!(&updated.scene().commands, &fresh.scene().commands);
    }

    #[test]
    fn whatever_the_user_does_messages_make_sense(
        first in shape(),
        second in shape(),
        inputs in prop::collection::vec(input(), 1..40),
    ) {
        let mut screen = screen(first);
        let middle = inputs.len() / 2;
        for (step, input) in inputs.into_iter().enumerate() {
            if step == middle {
                // Identities change from one view to the other: start counting again.
                screen.input(Input::PointerLeft);
                screen.input(Input::WindowFocused(false));
                screen.input(Input::PointerLeft);
                check(&screen.take_messages())?;
                screen.set(|shape| *shape = second.clone());
            }
            screen.input(input);
        }
        screen.input(Input::WindowFocused(false));
        screen.input(Input::PointerLeft);
        check(&screen.take_messages())?;
    }

    #[test]
    fn groups_are_closed_in_the_scene(shape in shape()) {
        use solstice_ui::scene::Command;
        let mut depth = 0_i32;
        for command in &screen(shape).scene().commands {
            match command {
                Command::Push(_) => depth += 1,
                Command::Pop => depth -= 1,
                _ => {}
            }
            prop_assert!(depth >= 0);
        }
        prop_assert_eq!(depth, 0);
    }
}

/// Elements are entered before they are left, and nothing remains hovered or dragged at the end.
fn check(messages: &[Msg]) -> Result<(), TestCaseError> {
    let (mut hovered, mut dragged) = (HashSet::new(), HashSet::new());
    for message in messages {
        let coherent = match *message {
            Msg::Enter(id) => hovered.insert(id),
            Msg::Leave(id) => hovered.remove(&id),
            Msg::Drag(id, DragPhase::Start) => dragged.insert(id),
            Msg::Drag(id, DragPhase::Move) => dragged.contains(&id),
            Msg::Drag(id, DragPhase::End | DragPhase::Cancel) => dragged.remove(&id),
            Msg::Click(id) => !dragged.contains(&id),
        };
        prop_assert!(coherent, "{message:?} in {messages:?}");
    }
    prop_assert!(hovered.is_empty() && dragged.is_empty(), "{messages:?}");
    Ok(())
}
