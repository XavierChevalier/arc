//! Shapes: drawn, chosen, moved, dressed.

use super::{
    FLOWERS, GARDEN, LINK, PICTURE, PLAN, POND, VEGETABLES, blank, click, drag, drawing, find,
    garden_on_screen, on, place, session,
};
use crate::support::{Screen, screen};
use solstice_application::features::boards::{BoardCommand, CanvasCommand, Tool};
use solstice_application::features::tabs::TabCommand;
use solstice_application::state::{Overlay, Question};
use solstice_domain::canvas::{ShapeKind, Viewport};
use solstice_domain::geometry::Rect;
use solstice_domain::page::Disposition;
use solstice_domain::theme::brand;
use solstice_ui::testing::{Query, button, role};
use solstice_ui::{Key, Modifiers, PointerButton, Role};

fn tool(name: &str) -> Query {
    let tools = role(Role::RadioGroup).named("Tools");
    role(Role::RadioButton).named(name).within(tools)
}

fn choice(group: &str, name: &str) -> Query {
    let group = role(Role::RadioGroup).named(group);
    role(Role::RadioButton).named(name).within(group)
}

fn selected(screen: &Screen) -> Vec<u64> {
    session(screen.state()).selection.iter().copied().collect()
}

#[test]
fn a_shape_is_drawn_with_its_tool() {
    let mut screen = screen(drawing(blank()));
    screen.click(tool("Rectangle"));
    drag(&mut screen, (100.0, 100.0), (260.0, 200.0));
    let shapes = &session(screen.state()).board().shapes;
    assert_eq!(shapes.len(), 1);
    assert_eq!(shapes[0].bounds, Rect::new(100.0, 100.0, 160.0, 100.0));
    assert!(matches!(shapes[0].kind, ShapeKind::Rectangle { .. }));
}

#[test]
fn a_click_with_a_shape_tool_is_enough() {
    let mut screen = screen(drawing(blank()));
    screen.press_key('e');
    click(&mut screen, 200.0, 200.0);
    let shapes = &session(screen.state()).board().shapes;
    assert!(matches!(shapes[0].kind, ShapeKind::Ellipse { .. }));
}

#[test]
fn letters_choose_the_tools() {
    let mut screen = screen(drawing(blank()));
    for (key, tool) in [
        ('h', Tool::Hand),
        ('p', Tool::Pen),
        ('r', Tool::Rectangle),
        ('e', Tool::Ellipse),
        ('a', Tool::Arrow),
        ('t', Tool::Text),
        ('v', Tool::Select),
    ] {
        screen.press_key(key);
        assert_eq!(session(screen.state()).tool, tool);
    }
}

#[test]
fn a_shape_follows_the_pointer() {
    let mut screen = garden_on_screen();
    let before = find(screen.state(), LINK).bounds;
    drag(&mut screen, (380.0, 155.0), (420.0, 247.0));
    let after = find(screen.state(), LINK).bounds;
    assert!((after.y - before.y - 92.0).abs() < 8.0, "{after:?}");
    assert_eq!(selected(&screen), [LINK]);
}

#[test]
fn a_handle_changes_the_size() {
    let mut screen = garden_on_screen();
    click(&mut screen, 90.0, 100.0);
    drag(&mut screen, (300.0, 220.0), (343.0, 251.0));
    let bounds = find(screen.state(), VEGETABLES).bounds;
    assert!(bounds.width > 250.0 && bounds.height > 150.0, "{bounds:?}");
    assert!((bounds.x - 80.0).abs() < 0.01, "the other corner moved");
}

#[test]
fn a_gesture_can_be_given_up() {
    let mut screen = garden_on_screen();
    let before = find(screen.state(), VEGETABLES);
    let (x, y) = place(screen.state(), 90.0, 100.0);
    screen.move_pointer(x, y);
    screen.press_button(PointerButton::Primary);
    screen.move_pointer(x + 80.0, y + 80.0);
    screen.press_key(Key::Escape);
    screen.release_button(PointerButton::Primary);
    assert_eq!(find(screen.state(), VEGETABLES), before);
}

#[test]
fn shift_adds_to_the_selection() {
    let mut screen = garden_on_screen();
    click(&mut screen, 90.0, 100.0);
    let (x, y) = place(screen.state(), 480.0, 155.0);
    screen.input(solstice_ui::Input::ModifiersChanged(Modifiers::SHIFT));
    screen.click_at(x, y);
    assert_eq!(selected(&screen), [VEGETABLES, FLOWERS]);
}

#[test]
fn a_frame_drawn_around_shapes_selects_them() {
    let mut screen = garden_on_screen();
    drag(&mut screen, (30.0, 30.0), (320.0, 235.0));
    assert!(selected(&screen).contains(&VEGETABLES));
    assert!(!selected(&screen).contains(&FLOWERS));
}

#[test]
fn a_colour_dresses_the_selection() {
    let mut screen = garden_on_screen();
    click(&mut screen, 90.0, 100.0);
    screen.click(choice("Colour", "Rose"));
    assert_eq!(find(screen.state(), VEGETABLES).color, brand::ROSE);
}

#[test]
fn a_fill_is_chosen_in_a_popup() {
    let mut screen = garden_on_screen();
    click(&mut screen, 90.0, 100.0);
    screen.click(button("Fill"));
    screen.click(choice("Solid fills", "Dawn"));
    let fill = Some(brand::DAWN);
    let kind = find(screen.state(), VEGETABLES).kind;
    assert_eq!(kind, ShapeKind::Rectangle { fill });
    screen.click(choice("Light fills", "No fill"));
    let kind = find(screen.state(), VEGETABLES).kind;
    assert_eq!(kind, ShapeKind::Rectangle { fill: None });
}

#[test]
fn only_what_a_shape_has_can_be_changed() {
    let mut screen = garden_on_screen();
    assert!(!screen.exists(role(Role::Toolbar).named("Style")));
    click(&mut screen, 385.0, 300.0);
    assert_eq!(selected(&screen), [PLAN]);
    assert!(screen.exists(choice("Size of the text", "Large")));
    assert!(!screen.exists(choice("Line", "Thick")));
    click(&mut screen, 380.0, 155.0);
    assert!(screen.exists(choice("Line", "Thick")));
    assert!(!screen.exists(button("Fill")));
}

#[test]
fn the_selection_goes_with_the_keyboard() {
    let mut screen = garden_on_screen();
    click(&mut screen, 90.0, 100.0);
    screen.press_key(Key::ArrowRight);
    screen.press_key((Modifiers::SHIFT, Key::ArrowDown));
    let bounds = find(screen.state(), VEGETABLES).bounds;
    assert_eq!((bounds.x, bounds.y), (81.0, 100.0));
    screen.press_key(Key::Delete);
    assert!(session(screen.state()).board().shape(VEGETABLES).is_none());
}

#[test]
fn what_was_done_can_be_undone_and_done_again() {
    let mut screen = garden_on_screen();
    click(&mut screen, 90.0, 100.0);
    screen.press_key(Key::Backspace);
    screen.press_key((Modifiers::CONTROL, 'z'.into()));
    assert!(session(screen.state()).board().shape(VEGETABLES).is_some());
    screen.click(button("Redo"));
    assert!(session(screen.state()).board().shape(VEGETABLES).is_none());
    screen.click(button("Undo"));
    assert!(session(screen.state()).board().shape(VEGETABLES).is_some());
}

#[test]
fn shapes_go_over_and_under_each_other() {
    let mut screen = garden_on_screen();
    click(&mut screen, 90.0, 100.0);
    screen.click(button("Order"));
    screen.click(role(Role::MenuItem).named("Bring to front"));
    let last = session(screen.state()).board().shapes.last().unwrap().id;
    assert_eq!(last, VEGETABLES);
}

#[test]
fn the_wheel_moves_the_board_and_zooms_under_the_pointer() {
    let mut screen = garden_on_screen();
    let sheet = role(Role::Canvas);
    let before = session(screen.state()).viewport;
    screen.wheel(sheet.clone(), -1.0);
    let moved = session(screen.state()).viewport;
    assert!(moved.origin.y > before.origin.y);

    // The wheel turns over the middle of the sheet.
    let middle = screen.bounds(sheet.clone());
    let middle = solstice_domain::geometry::Point::new(middle.width / 2.0, middle.height / 2.0);
    let under = moved.to_board(middle);
    screen.input(solstice_ui::Input::ModifiersChanged(Modifiers::CONTROL));
    screen.wheel(sheet, 1.0);
    let closer = session(screen.state()).viewport;
    assert!(closer.zoom > moved.zoom);
    assert!(closer.to_board(middle).distance(under) < 0.5);
}

#[test]
fn everything_can_be_shown_again() {
    let mut screen = garden_on_screen();
    let whole = session(screen.state()).viewport;
    screen.click(button("Zoom in"));
    screen.click(button("Zoom in"));
    assert!(session(screen.state()).viewport.zoom > Viewport::default().zoom);
    screen.click(button("156%"));
    screen.click(role(Role::MenuItem).named("Show everything"));
    assert_eq!(session(screen.state()).viewport, whole);
}

#[test]
fn a_picture_leads_back_to_its_page() {
    let mut screen = garden_on_screen();
    click(&mut screen, 190.0, 450.0);
    assert_eq!(selected(&screen), [PICTURE]);
    screen.click(button("Open the page on ponds.example.com"));
    let open = TabCommand::Open {
        url: POND.into(),
        disposition: Disposition::NewTab,
    };
    assert!(screen.messages().contains(&open.into()));
}

#[test]
fn pictures_land_where_they_are_dropped() {
    let mut screen = screen(drawing(blank()));
    let at = screen.bounds(role(Role::Canvas));
    screen.drop_files(role(Role::Canvas), ["/home/ada/pond.png".into()]);
    let drop = on(CanvasCommand::DropFiles {
        paths: vec!["/home/ada/pond.png".into()],
        position: solstice_domain::geometry::Point::new(at.width / 2.0, at.height / 2.0),
    });
    assert!(screen.messages().contains(&drop), "{:?}", screen.messages());
}

#[test]
fn the_clipboard_is_pasted_on_the_sheet_but_not_while_writing() {
    let mut screen = garden_on_screen();
    let paste = on(CanvasCommand::Paste);
    click(&mut screen, 385.0, 300.0);
    screen.press_key((Modifiers::CONTROL, 'v'.into()));
    assert!(screen.take_messages().contains(&paste));
    screen.press_key(Key::Enter);
    screen.press_key((Modifiers::CONTROL, 'v'.into()));
    assert!(!screen.take_messages().contains(&paste));
}

#[test]
fn the_paper_can_be_changed() {
    let mut screen = garden_on_screen();
    screen.click(button("Paper and more"));
    screen.click(choice("Paper", "Ink"));
    assert_eq!(session(screen.state()).board().background, brand::INK);
}

#[test]
fn deleting_a_board_asks_first() {
    let mut screen = garden_on_screen();
    screen.click(button("Paper and more"));
    screen.click(button("Delete the board"));
    let question = match &screen.state().window().overlay {
        Some(Overlay::Confirm(confirmation)) => Some(confirmation.question.clone()),
        _ => None,
    };
    let name = "Garden".into();
    assert_eq!(question, Some(Question::DeleteBoard { name }));
    let kept = screen.state().state().boards.get(GARDEN);
    assert!(kept.is_some());
}

#[test]
fn a_board_that_goes_away_leaves_nothing_broken() {
    let mut screen = garden_on_screen();
    screen.set(|browser| browser.send(BoardCommand::Erase(GARDEN)));
    screen.settle();
    assert!(!screen.exists(role(Role::Canvas)));
}

/// Goes to the sheet with the Tab key, as someone without a pointer.
fn enter_sheet(screen: &mut Screen) {
    screen.request_focus("canvas");
}

#[test]
fn a_shape_is_made_chosen_and_changed_without_the_pointer() {
    let mut screen = screen(drawing(blank()));
    enter_sheet(&mut screen);
    screen.press_key('r');
    screen.press_key(Key::Enter);
    let made = session(screen.state()).board().shapes[0].clone();
    assert!(matches!(made.kind, ShapeKind::Rectangle { .. }));
    screen.press_key((Modifiers::CONTROL, Key::ArrowRight));
    screen.press_key(Key::ArrowDown);
    let changed = &session(screen.state()).board().shapes[0];
    assert!(changed.bounds.width > made.bounds.width);
    assert!(changed.bounds.y > made.bounds.y);
}

#[test]
fn the_shape_the_keys_come_to_is_announced() {
    let mut screen = garden_on_screen();
    enter_sheet(&mut screen);
    let mut heard = Vec::new();
    for _ in 0..3 {
        screen.press_key('n');
        let chosen = selected(&screen);
        assert_eq!(chosen.len(), 1);
        heard.push(screen.find(role(Role::Status).containing(" of ")).name);
    }
    heard.dedup();
    assert_eq!(heard.len(), 3, "{heard:?}");
}
