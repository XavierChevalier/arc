use super::checks;
use crate::session::{Outcome, Session, title_of};
use solstice_application::ports::engine::{Button, Buttons, Modifiers, PageInput};
use solstice_domain::geometry::Point;
use solstice_domain::ids::TabId;

checks![
    something_can_be_dragged_and_dropped_inside_the_page,
    a_drag_can_be_over_before_it_is_noticed,
    a_drag_can_be_abandoned,
];

const DRAG: &str = "<style>div { position: fixed; top: 0; width: 100px; height: 100px }</style>
    <div id=a draggable=true style='background:red'>drag</div>
    <div id=b style='left:300px;background:blue'></div><script>
    const say = text => document.title = text;
    a.ondragstart = event => event.dataTransfer.setData('text/plain', 'cargo');
    a.ondragend = event => { if (!window.dropped) say(`ended ${event.dataTransfer.dropEffect}`) };
    b.ondragenter = b.ondragover = event => { event.preventDefault(); say('over'); };
    b.ondrop = event => { event.preventDefault(); window.dropped = true;
        say(`dropped ${event.dataTransfer.getData('text/plain')}`); };</script>";

/// Takes the red square and holds it over the blue one.
fn hold_over_target(session: &mut Session, path: &str) -> Result<TabId, String> {
    let tab = session.show(path, DRAG)?;
    let modifiers = Modifiers::default();
    let (position, button) = (Point::new(50.0, 50.0), Button::Left);
    session.point_at(tab, 50.0, 50.0);
    session.input(
        tab,
        PageInput::PointerPressed {
            position,
            button,
            clicks: 1,
            modifiers,
        },
    );
    let mut x = 50.0;
    session.wait("the target to notice", |session| {
        x = if x < 350.0 {
            x + 20.0
        } else {
            x + 1.0 - 2.0 * (x % 2.0)
        };
        carry_to(session, tab, x);
        session
            .events
            .iter()
            .any(|event| title_of(event, tab).is_some_and(|title| title == "over"))
            .then_some(())
    })?;
    Ok(tab)
}

fn carry_to(session: &mut Session, tab: TabId, x: f32) {
    let (position, modifiers) = (Point::new(x, 50.0), Modifiers::default());
    let buttons = Buttons {
        left: true,
        ..Buttons::default()
    };
    session.input(
        tab,
        PageInput::PointerMoved {
            position,
            modifiers,
            buttons,
        },
    );
}

fn something_can_be_dragged_and_dropped_inside_the_page(session: &mut Session) -> Outcome {
    // Released where it was held, held there for a moment, or released a little further.
    for (path, held, released) in [
        ("/drop", 1, 350.0),
        ("/drop-still", 3, 350.0),
        ("/drop-further", 1, 380.0),
    ] {
        let tab = hold_over_target(session, path)?;
        for _ in 0..held {
            carry_to(session, tab, 350.0);
        }
        let (position, modifiers) = (Point::new(released, 50.0), Modifiers::default());
        let button = Button::Left;
        session.input(
            tab,
            PageInput::PointerReleased {
                position,
                button,
                clicks: 1,
                modifiers,
            },
        );
        session
            .title(tab, "dropped cargo")
            .map_err(|error| format!("{path}: {error}"))?;
    }
    Ok(())
}

fn a_drag_can_be_over_before_it_is_noticed(session: &mut Session) -> Outcome {
    let tab = session.show("/drop-quick", DRAG)?;
    let (from, to, button) = (
        Point::new(50.0, 50.0),
        Point::new(350.0, 50.0),
        Button::Left,
    );
    let (clicks, modifiers) = (1, Modifiers::default());
    session.point_at(tab, from.x, from.y);
    session.input(
        tab,
        PageInput::PointerPressed {
            position: from,
            button,
            clicks,
            modifiers,
        },
    );
    carry_to(session, tab, 200.0);
    carry_to(session, tab, to.x);
    session.input(
        tab,
        PageInput::PointerReleased {
            position: to,
            button,
            clicks,
            modifiers,
        },
    );
    session.title(tab, "dropped cargo")
}

fn a_drag_can_be_abandoned(session: &mut Session) -> Outcome {
    let tab = hold_over_target(session, "/drag-escape")?;
    session.press(tab, 0x1b, None, Modifiers::default());
    session.title(tab, "ended none")
}
