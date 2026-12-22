use super::checks;
use crate::session::{Outcome, Session, ensure, title_of};
use solstice_application::ports::engine::{
    Button, Buttons, Cursor, EngineEvent, Modifiers, PageInput, WebEngine,
};
use solstice_domain::geometry::Point;
use solstice_domain::ids::TabId;

checks![
    something_can_be_dragged_and_dropped_inside_the_page,
    a_drag_can_be_over_before_it_is_noticed,
    a_drag_can_be_abandoned,
    files_of_another_application_can_be_dropped_on_the_page,
    a_file_with_any_name_can_be_dropped,
    files_the_page_does_not_want_change_nothing,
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

/// Writes files in the directory of the checks and drops them on the page.
fn drop_files(session: &mut Session, tab: TabId, x: f32, files: &[(&str, &str)]) -> Outcome {
    let mut paths = Vec::new();
    for (name, text) in files {
        let path = session.directory.join(name);
        std::fs::write(&path, text).map_err(|error| error.to_string())?;
        paths.push(path);
    }
    let position = Point::new(x, 50.0);
    session.input(tab, PageInput::DropFiles { position, paths });
    Ok(())
}

/// Reads what is dropped on the blue square.
fn reader() -> String {
    format!(
        "{DRAG}<script>b.ondrop = async event => {{
            event.preventDefault();
            const read = async file => `${{file.name}}=${{await file.text()}}`;
            const files = await Promise.all([...event.dataTransfer.files].map(read));
            say(`got ${{files.join(' ')}} ${{event.isTrusted}} ${{event.clientX}}`) }}</script>"
    )
}

fn files_of_another_application_can_be_dropped_on_the_page(session: &mut Session) -> Outcome {
    let tab = session.show("/drop-files", &reader())?;
    session.point_at(tab, 20.0, 20.0);
    // Again: the first drop must leave nothing behind.
    for (index, name) in ["one", "two"].into_iter().enumerate() {
        let name = format!("{name} & co.txt");
        let text = format!("text {index}");
        drop_files(session, tab, 350.0, &[(&name, &text), ("other.txt", "x")])?;
        session.title(tab, &format!("got {name}={text} other.txt=x true 350"))?;
    }
    let cursor = session.engine.cursor(tab);
    ensure!(cursor == Cursor::Default, "the pointer is {cursor:?}");
    // What belongs to the page can still be dragged.
    let tab = hold_over_target(session, "/drag-after-files")?;
    session.press(tab, 0x1b, None, Modifiers::default());
    session.title(tab, "ended none")
}

/// Whatever the locale these checks run in.
fn a_file_with_any_name_can_be_dropped(session: &mut Session) -> Outcome {
    let tab = session.show("/drop-accents", &reader())?;
    drop_files(session, tab, 350.0, &[("été.txt", "1"), ("plain.txt", "2")])?;
    let got = session.report(tab, "got ")?;
    ensure!(got == "été.txt=1 plain.txt=2 true 350", "got {got}");
    Ok(())
}

fn files_the_page_does_not_want_change_nothing(session: &mut Session) -> Outcome {
    let html = "<h1>text</h1><script>onclick = () => document.title = 'still here'</script>";
    let tab = session.show("/unwanted-files", html)?;
    session.events.clear();
    drop_files(
        session,
        tab,
        50.0,
        &[("unwanted.html", "<title>file</title>")],
    )?;
    session.never("a visit", |event| {
        matches!(
            event,
            EngineEvent::Navigated { .. } | EngineEvent::LoadFailed { .. }
        )
        .then_some(())
    })?;
    session.click(tab, 300.0, 300.0);
    session.title(tab, "still here")
}
