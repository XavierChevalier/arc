//! Every control on one page, used at random.

use proptest::prelude::*;
use solstice_ui::accesskit::Role;
use solstice_ui::controls::{
    ButtonLook, MenuItem, Tokens, Tone, button, checkbox, dialog, icon_button, menu, popover,
    segmented, select, slider, switch, text_input, toast, toasts,
};
use solstice_ui::prelude::*;
use solstice_ui::scene::Command;
use solstice_ui::testing::{Harness, role};
use solstice_ui::{Input, KeyInput, PointerButton, WheelDelta, gallery};

#[derive(Clone, Debug, PartialEq)]
struct Page {
    name: String,
    note: String,
    on: bool,
    volume: f32,
    side: usize,
    engine: Option<usize>,
    asking: bool,
    rows: Vec<u64>,
    messages: Vec<u64>,
}

impl Default for Page {
    fn default() -> Self {
        Self {
            name: "Orchard".to_owned(),
            note: "One\ntwo three four five six seven\n\nlast".to_owned(),
            on: false,
            volume: 0.3,
            side: 0,
            engine: None,
            asking: false,
            rows: (0..12).collect(),
            messages: Vec::new(),
        }
    }
}

#[derive(Clone, Debug)]
enum Msg {
    Name(String),
    Note(String),
    Toggle,
    Volume(f32),
    Side(usize),
    Engine(usize),
    Ask(bool),
    Remove(u64),
    Move(u64, u64),
    Gone(u64),
    Nothing,
}

fn update(page: &mut Page, message: Msg) {
    match message {
        Msg::Name(name) => page.name = name,
        Msg::Note(note) => page.note = note,
        Msg::Toggle => page.on = !page.on,
        Msg::Volume(volume) => page.volume = volume,
        Msg::Side(side) => page.side = side,
        Msg::Engine(engine) => page.engine = Some(engine),
        Msg::Ask(asking) => page.asking = asking,
        Msg::Remove(id) => {
            page.rows.retain(|row| *row != id);
            page.messages.retain(|message| *message != id);
            page.messages.push(id);
        }
        Msg::Move(id, before) if id != before => {
            page.rows.retain(|row| *row != id);
            let at = page.rows.iter().position(|row| *row == before);
            page.rows.insert(at.unwrap_or(page.rows.len()), id);
        }
        Msg::Gone(id) => page.messages.retain(|message| *message != id),
        Msg::Move(..) | Msg::Nothing => {}
    }
}

fn controls(tokens: &Tokens, page: &Page) -> Element<Msg> {
    let value = Adjustable::new(page.volume, 0.0..=1.0).step(0.05);
    let name = text_field(page.name.clone())
        .on_change(Msg::Name)
        .completion("s of apples");
    let note = text_field(page.note.clone())
        .multiline()
        .on_change(Msg::Note);
    let (sides, engines) = (["Left", "Right"], ["Ant", "Bee", "Cicada"]);
    column()
        .gap(6.0)
        .width(220.0)
        .align(Align::Start)
        .child(text_input(tokens, "Name", name).width(200.0))
        .child(text_input(tokens, "Note", note).size(200.0, 60.0))
        .child(switch(tokens, "Sounds", page.on, Msg::Toggle))
        .child(checkbox(tokens, "Badges", page.on, Msg::Toggle))
        .child(slider(tokens, "Volume", value, Msg::Volume))
        .child(segmented(
            tokens,
            "Side",
            sides.into_iter().zip((0..).map(Msg::Side)),
            page.side,
        ))
        .child(select(
            tokens,
            "Engine",
            engines.into_iter().zip((0..).map(Msg::Engine)),
            page.engine,
            "Pick one",
        ))
        .child(button(tokens, ButtonLook::Danger, "Delete").on_click(Msg::Ask(true)))
}

fn rows(tokens: &Tokens, page: &Page) -> Element<Msg> {
    let tokens = *tokens;
    let rows = page.rows.iter().map(move |&id| {
        let more = move || {
            vec![
                MenuItem::new("Remove", Msg::Remove(id)).danger(),
                MenuItem::new("First", Msg::Move(id, 0)),
            ]
        };
        let items = move || {
            let items = [
                MenuItem::new("Keep", Msg::Nothing),
                MenuItem::submenu("More", more),
                MenuItem::new("Never", Msg::Nothing).disabled(true),
            ];
            menu(&tokens, items)
        };
        row()
            .key(("row", id))
            .role(Role::ListItem)
            .height(24.0)
            .shrink(0.0)
            .hover_group()
            .when_hovered(|s| s.fill(tokens.colors.hover))
            .on_click(Msg::Nothing)
            .on_key(Key::Delete, Msg::Remove(id))
            .context_menu(items)
            .draggable(id)
            .on_drop(move |carried: Carried<'_, u64>| Msg::Move(*carried.payload, id))
            .glide(motion::ROWS)
            .presence(Presence::fade().collapse(), motion::ROWS)
            .child(text(format!("Row {id}")).fill_space())
            .child(icon_button(&tokens, "close", format!("Close {id}")).on_click(Msg::Remove(id)))
    });
    column()
        .key("rows")
        .role(Role::List)
        .label("Rows")
        .size(200.0, 150.0)
        .scroll_y()
        .arrow_keys(ArrowKeys::VERTICAL)
        .children(rows)
}

fn view(page: &Page) -> Element<Msg> {
    let tokens = gallery::light();
    let about = move || {
        let field = text_field("fixed").read_only(true);
        popover(&tokens)
            .child(text_input(&tokens, "Address", field))
            .child(
                button(&tokens, ButtonLook::Plain, "Fine")
                    .on_click(Msg::Toggle)
                    .dismisses(),
            )
    };
    let question = page.asking.then(|| {
        dialog(&tokens, "Delete it?", Msg::Ask(false))
            .body(text("There is no way back."))
            .action(button(&tokens, ButtonLook::Plain, "Keep").on_click(Msg::Ask(false)))
            .action(button(&tokens, ButtonLook::Danger, "Go on").on_click(Msg::Remove(3)))
            .element()
    });
    let messages = page.messages.iter().map(|&id| {
        let toast = toast(&tokens, Tone::Neutral, format!("Removed {id}"));
        toast.key(("gone", id)).expires_after(2000.0, Msg::Gone(id))
    });
    let head = icon_button(&tokens, "info", "About").popup(about);
    let side = column().gap(8.0).child(head).child(rows(&tokens, page));
    let body = row()
        .align(Align::Start)
        .gap(20.0)
        .child(controls(&tokens, page))
        .child(side);
    column()
        .padding(10.0)
        .fill(tokens.colors.panel)
        .child(body)
        .children(question)
        .child(toasts(messages))
}

#[derive(Clone, Debug)]
enum Act {
    Input(Input),
    Key(Modifiers, Key),
    Click(f32, f32, PointerButton),
    Drag([f32; 4]),
    Wait(f64),
    Calm(bool),
}

fn act() -> impl Strategy<Value = Act> {
    let place = || (-10.0_f32..510.0, -10.0_f32..410.0);
    let keys = [
        Key::Tab,
        Key::Enter,
        Key::Space,
        Key::Escape,
        Key::ArrowUp,
        Key::ArrowDown,
        Key::ArrowLeft,
        Key::ArrowRight,
        Key::Home,
        Key::End,
        Key::PageUp,
        Key::PageDown,
        Key::Backspace,
        Key::Delete,
        Key::Function(10),
    ];
    let letters = ['a', 'e', 'é', 'm', 'z', 'x', 'c', 'v', 'k'].map(Key::from);
    let keys = prop::sample::select(keys.into_iter().chain(letters).collect::<Vec<_>>());
    let held = [
        Modifiers::NONE,
        Modifiers::NONE,
        Modifiers::SHIFT,
        Modifiers::CONTROL,
    ];
    let held = prop::sample::select(held.to_vec());
    let button = [
        PointerButton::Primary,
        PointerButton::Primary,
        PointerButton::Secondary,
    ];
    let button = prop::sample::select(button.to_vec());
    let input = prop_oneof![
        3 => place().prop_map(|(x, y)| Input::PointerMoved(Point::new(x, y))),
        1 => button.clone().prop_map(Input::PointerPressed),
        1 => button.clone().prop_map(Input::PointerReleased),
        1 => Just(Input::PointerLeft),
        1 => any::<bool>().prop_map(Input::FingersResting),
        1 => (-200.0_f32..200.0).prop_map(|y| Input::Wheel(WheelDelta::Pixels { x: 0.0, y })),
        1 => Just(Input::ImePreedit { text: "かん".to_owned(), cursor: Some((3, 6)) }),
        1 => Just(Input::ImeCommit("漢".to_owned())),
        1 => Just(Input::Paste("two\r\nlines".to_owned())),
        1 => any::<bool>().prop_map(Input::WindowFocused),
    ];
    prop_oneof![
        3 => input.prop_map(Act::Input),
        5 => (held, keys).prop_map(|(held, key)| Act::Key(held, key)),
        4 => (place(), button).prop_map(|((x, y), button)| Act::Click(x, y, button)),
        1 => (place(), place()).prop_map(|(from, to)| Act::Drag([from.0, from.1, to.0, to.1])),
        3 => (0.0_f64..700.0).prop_map(Act::Wait),
        1 => any::<bool>().prop_map(Act::Calm),
    ]
}

type Screen = Harness<Page, Msg>;

fn play(screen: &mut Screen, act: Act) {
    match act {
        Act::Input(input) => {
            screen.input(input);
        }
        Act::Key(held, key) => {
            screen.input(Input::KeyDown(KeyInput::new((held, key))));
        }
        Act::Click(x, y, button) => {
            screen.move_pointer(x, y);
            screen.press_button(button);
            screen.release_button(button);
        }
        Act::Drag([x, y, to_x, to_y]) => {
            screen.move_pointer(x, y);
            screen.press_button(PointerButton::Primary);
            screen.move_pointer(f32::midpoint(x, to_x), f32::midpoint(y, to_y));
            screen.move_pointer(to_x, to_y);
            screen.release_button(PointerButton::Primary);
        }
        Act::Wait(millis) => screen.advance(millis),
        Act::Calm(calm) => screen.ui().set_reduced_motion(calm),
    }
}

/// What holds at any time.
fn check(screen: &mut Screen) -> Result<(), TestCaseError> {
    prop_assert_eq!(screen.ui().duplicate_keys(), &[] as &[String]);
    // Panics if the tree does not hold together.
    accesskit_consumer::Tree::new(screen.ui().accessibility_tree(), true);
    let focused = screen.focused();
    prop_assert!(
        focused.as_ref().is_none_or(|focused| !focused.disabled),
        "{focused:?}"
    );
    if screen.state().asking && !screen.exists(role(Role::Menu)) {
        let inside = screen.find_all(role(Role::Button));
        let names: Vec<_> = inside.iter().map(|found| found.name.as_str()).collect();
        prop_assert!(names.contains(&"Go on"));
        prop_assert!(focused.is_some_and(|focused| ["Keep", "Go on"].contains(&&*focused.name)));
    }
    for command in &screen.scene().commands {
        if let Command::Quad(quad) = command {
            let Rect {
                x,
                y,
                width,
                height,
            } = quad.rect;
            let numbers = [x, y, width, height];
            prop_assert!(
                numbers.iter().all(|number| number.is_finite()),
                "{numbers:?}"
            );
        }
    }
    Ok(())
}

/// Puts everything down, without changing what the application knows.
fn put_down(screen: &mut Screen) {
    screen.input(Input::WindowFocused(false));
    screen.input(Input::WindowFocused(true));
    screen.input(Input::PointerLeft);
    screen.input(Input::ModifiersChanged(Modifiers::NONE));
    screen.set(|page| {
        page.asking = false;
        page.messages.clear();
    });
    screen.ui().clear_focus();
    screen.ui().set_reduced_motion(false);
    screen.refresh();
    screen.settle();
    for scrolled in ["Rows", "Note"] {
        screen.swipe(scrolled, 0.0, 5000.0);
    }
    screen.leave();
    screen.settle();
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn nothing_breaks_and_nothing_remains(acts in prop::collection::vec(act(), 1..40)) {
        let mut screen = Harness::new(Page::default(), view).on_message(update).size(500.0, 400.0);
        for act in acts {
            play(&mut screen, act);
            check(&mut screen)?;
        }
        put_down(&mut screen);
        let mut fresh = Harness::new(screen.state().clone(), view).size(500.0, 400.0);
        put_down(&mut fresh);
        prop_assert_eq!(screen.dump_layout(), fresh.dump_layout());
        prop_assert_eq!(&screen.scene().commands, &fresh.scene().commands);
    }
}
