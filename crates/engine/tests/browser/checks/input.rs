use super::checks;
use crate::session::{Outcome, Session, ensure, title_of};
use solstice_application::ports::engine::{
    Button, Cursor, EditCommand, EngineEvent, EngineRequest, KeyInput, Modifiers, PageInput,
    WebEngine,
};
use solstice_domain::geometry::Point;
use solstice_domain::ids::TabId;

checks![
    a_click_reaches_the_element_under_the_pointer,
    a_double_click_selects_a_word,
    keys_type_text_and_reach_scripts_in_order,
    shortcuts_reach_the_page,
    text_is_composed_then_committed,
    an_abandoned_composition_leaves_nothing,
    the_wheel_scrolls_down_and_keeps_small_movements,
    the_pointer_changes_with_what_is_under_it,
    the_page_knows_when_the_pointer_leaves,
    the_address_of_a_hovered_link_is_reported,
    the_back_button_of_the_mouse_goes_back,
    two_fingers_to_the_right_go_back_unless_the_page_uses_them,
    a_busy_page_is_not_left_for_what_it_scrolled,
    focus_follows_the_application,
    another_site_in_the_same_page_has_the_focus,
    a_key_is_named_after_what_is_written_on_it,
    a_foreign_key_reaches_the_frame_that_has_the_focus,
    editing_commands_work_on_the_selection,
];

const FIELD: &str = "<body style='margin:0'><textarea id=t style='width:400px;height:200px'>\
                     </textarea><script>t.focus();\
                     const say = text => document.title = text;";

fn a_click_reaches_the_element_under_the_pointer(session: &mut Session) -> Outcome {
    let html = "<button style='position:fixed;left:100px;top:50px;width:80px;height:40px'
        onclick=\"document.title = `hit ${event.clientX} ${event.clientY} ${event.isTrusted}`\">
        b</button>";
    let tab = session.show("/click", html)?;
    session.click(tab, 120.0, 60.0);
    session.title(tab, "hit 120 60 true")
}

fn a_double_click_selects_a_word(session: &mut Session) -> Outcome {
    let html = "<p style='position:fixed;left:0;top:0;font:20px monospace'>hello world</p><script>
        document.onselectionchange = () => document.title = `[${getSelection()}]`</script>";
    let tab = session.show("/double", html)?;
    let (position, modifiers) = (Point::new(30.0, 30.0), Modifiers::default());
    session.click(tab, position.x, position.y);
    let button = Button::Left;
    session.input(
        tab,
        PageInput::PointerPressed {
            position,
            button,
            clicks: 2,
            modifiers,
        },
    );
    session.input(
        tab,
        PageInput::PointerReleased {
            position,
            button,
            clicks: 2,
            modifiers,
        },
    );
    session.title(tab, "[hello]")
}

fn keys_type_text_and_reach_scripts_in_order(session: &mut Session) -> Outcome {
    let html = format!(
        "{FIELD} const log = [];
        for (const kind of ['keydown', 'keypress', 'input', 'keyup'])
            t.addEventListener(kind, event => {{
                log.push(kind + (event.key ?? event.data));
                say(log.join(' '));
            }});</script>"
    );
    let tab = session.show("/keys", &html)?;
    session.type_text(tab, "a");
    session.title(tab, "keydowna keypressa inputa keyupa")?;
    let html = format!("{FIELD} t.oninput = () => say(JSON.stringify(t.value));</script>");
    let tab = session.show("/typing", &html)?;
    session.type_text(tab, "hi there");
    session.press(tab, 0x0d, Some("\r"), Modifiers::default());
    session.press(tab, 0, Some("\u{1f600}"), Modifiers::default());
    session.press(tab, 0x08, Some("\u{8}"), Modifiers::default());
    session.press(tab, 0x08, Some("\u{8}"), Modifiers::default());
    session.title(tab, r#""hi there""#)
}

fn shortcuts_reach_the_page(session: &mut Session) -> Outcome {
    let html = format!(
        "{FIELD} onkeydown = event => {{
            if (event.ctrlKey && event.key == 'k') {{ event.preventDefault(); say('palette'); }}
        }};</script>"
    );
    let tab = session.show("/shortcut", &html)?;
    let control = Modifiers {
        control: true,
        ..Modifiers::default()
    };
    session.press(tab, u16::from(b'K'), Some("k"), control);
    session.title(tab, "palette")
}

fn text_is_composed_then_committed(session: &mut Session) -> Outcome {
    let html = format!(
        "{FIELD}
        t.addEventListener('compositionupdate', event => say(`composing ${{event.data}}`));
        t.addEventListener('compositionend', () => say(`done ${{t.value}}`));</script>"
    );
    let tab = session.show("/ime", &html)?;
    session.input(
        tab,
        PageInput::Compose {
            text: "にほ".into(),
            cursor: Some((6, 6)),
        },
    );
    session.title(tab, "composing にほ")?;
    session.wait("a place for the input method", |session| {
        session.engine.composition_area(tab)
    })?;
    session.input(
        tab,
        PageInput::Commit {
            text: "日本".into(),
        },
    );
    session.title(tab, "done 日本")
}

fn an_abandoned_composition_leaves_nothing(session: &mut Session) -> Outcome {
    let html = format!(
        "{FIELD} t.addEventListener('compositionstart', () => say('start'));
        t.addEventListener('compositionend', () => say(`left [${{t.value}}]`));</script>"
    );
    let tab = session.show("/ime-cancel", &html)?;
    session.input(
        tab,
        PageInput::Compose {
            text: "ka".into(),
            cursor: None,
        },
    );
    session.title(tab, "start")?;
    session.input(
        tab,
        PageInput::Compose {
            text: String::new(),
            cursor: None,
        },
    );
    session.title(tab, "left []")
}

fn the_wheel_scrolls_down_and_keeps_small_movements(session: &mut Session) -> Outcome {
    let html = "<body style='height:9000px'><script>
        onscroll = () => document.title = `at ${Math.round(scrollY)}`</script>";
    let tab = session.show("/wheel", html)?;
    let position = Point::new(200.0, 200.0);
    for _ in 0..10 {
        let delta = Point::new(0.0, -12.5);
        let modifiers = Modifiers::default();
        session.input(
            tab,
            PageInput::Wheel {
                position,
                delta,
                precise: true,
                modifiers,
            },
        );
    }
    session.title(tab, "at 125")
}

fn the_pointer_changes_with_what_is_under_it(session: &mut Session) -> Outcome {
    let html = "<style>div { position: fixed; top: 0; width: 100px; height: 100px }</style>
        <div style='cursor:pointer'></div><div style='left:100px;cursor:ew-resize'></div>
        <div style='left:200px;cursor:none'></div>";
    let tab = session.show("/cursor", html)?;
    let places = [
        (50.0, Cursor::Pointer),
        (150.0, Cursor::ResizeHorizontal),
        (250.0, Cursor::Hidden),
    ];
    for (x, expected) in places {
        session.point_at(tab, x, 50.0);
        session.wait(&format!("the pointer {expected:?}"), |session| {
            (session.engine.cursor(tab) == expected).then_some(())
        })?;
    }
    Ok(())
}

fn the_page_knows_when_the_pointer_leaves(session: &mut Session) -> Outcome {
    let html = "<script>document.documentElement.onmouseleave = () =>
        document.title = 'left'</script>";
    let tab = session.show("/leave", html)?;
    session.point_at(tab, 50.0, 50.0);
    session.input(tab, PageInput::PointerLeft);
    session.title(tab, "left")
}

fn the_address_of_a_hovered_link_is_reported(session: &mut Session) -> Outcome {
    let html = "<a href='https://example.com/x' style='position:fixed;left:0;top:0;width:100px;\
                height:100px'>link</a>";
    let tab = session.show("/hover", html)?;
    let hovered = |event: &EngineEvent| match event {
        EngineEvent::LinkHovered { url, .. } => Some(url.clone()),
        _ => None,
    };
    session.point_at(tab, 50.0, 50.0);
    let url = session.event("a hovered link", |event| hovered(event).flatten())?;
    ensure!(url == "https://example.com/x", "hovered {url}");
    session.point_at(tab, 500.0, 500.0);
    session
        .event("the link to be left", |event| {
            hovered(event).filter(Option::is_none)
        })
        .map(drop)
}

fn the_back_button_of_the_mouse_goes_back(session: &mut Session) -> Outcome {
    let tab = session.show("/mouse-1", "<title>first</title>")?;
    let url = session.server.page("/mouse-2", "<title>second</title>");
    session.request(EngineRequest::Navigate { tab, url });
    session.title(tab, "second")?;
    session.loaded(tab)?;
    session.events.clear();
    session.click_with(tab, 10.0, 10.0, Button::Back, Modifiers::default());
    session.event("the first page", |event| {
        matches!(event, EngineEvent::Navigated { url, .. } if url.ends_with("/mouse-1"))
            .then_some(())
    })
}

fn swipe_right(session: &mut Session, tab: TabId) {
    session.input(tab, PageInput::FingersResting(true));
    for _ in 0..10 {
        session.input(
            tab,
            PageInput::Wheel {
                position: Point::new(50.0, 50.0),
                delta: Point::new(20.0, 1.0),
                precise: true,
                modifiers: Modifiers::default(),
            },
        );
    }
    session.input(tab, PageInput::FingersResting(false));
}

/// A second page, whose list can go back by 150 pixels and says where it stops.
fn show_list(session: &mut Session, name: &str, script: &str) -> Result<TabId, String> {
    let tab = session.show(&format!("/{name}-1"), "<title>first</title>")?;
    let html = format!(
        "<body style='margin:0'>
        <div id=strip style='width:300px;height:300px;overflow-x:auto'>
        <div style='width:3000px;height:200px'></div></div><script>
        strip.scrollLeft = 150;
        strip.onscrollend = () => document.title = `at ${{strip.scrollLeft}}`;
        {script}</script>"
    );
    let path = format!("/{name}-2");
    let url = session.prepare(&path, &html);
    session.events.clear();
    session.request(EngineRequest::Navigate { tab, url });
    session.on_screen(tab, &path)?;
    Ok(tab)
}

fn is_first_page(event: &EngineEvent) -> Option<()> {
    let is_first = matches!(event, EngineEvent::Navigated { url, .. } if url.ends_with("-1"));
    is_first.then_some(())
}

fn two_fingers_to_the_right_go_back_unless_the_page_uses_them(session: &mut Session) -> Outcome {
    let tab = show_list(session, "swipe", "")?;
    // Here the list has something to show on its left, and goes there.
    swipe_right(session, tab);
    session.title(tab, "at 0")?;
    session.never("the first page", is_first_page)?;
    swipe_right(session, tab);
    session.event("the first page", is_first_page)
}

/// Chromium scrolls without waiting for the scripts of the page: when they hear of the wheel, the
/// list may have reached its edge already.
fn a_busy_page_is_not_left_for_what_it_scrolled(session: &mut Session) -> Outcome {
    let work = "onmousemove = () => {
        const start = performance.now();
        while (performance.now() < start + 500);
    };";
    let tab = show_list(session, "busy", work)?;
    session.point_at(tab, 50.0, 50.0);
    swipe_right(session, tab);
    session.title(tab, "at 0")?;
    session.never("the first page", is_first_page)
}

fn focus_follows_the_application(session: &mut Session) -> Outcome {
    let html = "<script>onblur = () => document.title = 'blur';
        onfocus = () => document.title = 'focus';</script>";
    let tab = session.show("/focus", html)?;
    session.request(EngineRequest::Focus {
        tab,
        focused: false,
    });
    session.title(tab, "blur")?;
    session.request(EngineRequest::Focus { tab, focused: true });
    session.title(tab, "focus")
}

fn another_site_in_the_same_page_has_the_focus(session: &mut Session) -> Outcome {
    let tab = session.show("/one-site", "<p>one</p>")?;
    session.server.page(
        "/other-site",
        "<p>two</p><script>
        setInterval(() => document.title = `focus ${document.hasFocus()}`, 20)</script>",
    );
    let url = session.server.address("localhost", "/other-site");
    session.request(EngineRequest::Navigate { tab, url });
    session.title(tab, "focus true")
}

/// Strokes a key of a French keyboard, given by its Windows code, its X11 number and its sign.
fn french(session: &mut Session, tab: TabId, (virtual_key, native_key, written): (u8, u32, &str)) {
    for pressed in [true, false] {
        let key = KeyInput {
            pressed,
            repeat: false,
            virtual_key: virtual_key.into(),
            native_key,
            text: pressed.then(|| written.to_owned()),
            written: Some(written.to_owned()),
            modifiers: Modifiers::default(),
        };
        session.input(tab, PageInput::Key(key));
    }
}

fn a_foreign_key_reaches_the_frame_that_has_the_focus(session: &mut Session) -> Outcome {
    session.server.page(
        "/framed-field",
        "<input id=t oninput='parent.postMessage(t.value, `*`)' autofocus>
        <script>onfocus = () => parent.postMessage(`ready`, `*`)</script>",
    );
    let inner = session.server.address("localhost", "/framed-field");
    let html = format!(
        "<iframe src='{inner}' style='position:fixed;left:0;top:0;width:300px;height:200px'>
        </iframe><script>onmessage = ({{ data }}) => document.title = `heard ${{data}}`</script>"
    );
    let tab = session.show("/around-field", &html)?;
    session.wait("the frame to have the focus", |session| {
        session.click(tab, 60.0, 20.0);
        let ready = |event: &EngineEvent| title_of(event, tab).as_deref() == Some("heard ready");
        session.events.iter().any(ready).then_some(())
    })?;
    french(session, tab, (b'2', 11, "é"));
    session.title(tab, "heard é")
}

/// Terminals and editors in pages type the name of the key.
fn a_key_is_named_after_what_is_written_on_it(session: &mut Session) -> Outcome {
    let html = format!(
        "{FIELD} const keys = [];
        for (const type of ['keydown', 'keypress', 'keyup']) t.addEventListener(type, (event) => {{
            keys.push(`${{type}} ${{event.key}} ${{event.code}} ${{event.keyCode}}`);
            if (keys.length === 12) say(`${{t.value}}: ${{keys.join(', ')}}`);
        }});</script>"
    );
    let tab = session.show("/azerty", &html)?;
    // The key of `A`, the one of `é`, and the one of `_` with AltGr.
    french(session, tab, (b'A', 24, "a"));
    french(session, tab, (b'2', 11, "é"));
    french(session, tab, (b'8', 17, "\\"));
    session.press(tab, b'B'.into(), Some("b"), Modifiers::default());
    session.title(
        tab,
        "aé\\b: keydown a KeyQ 65, keypress a KeyQ 97, keyup a KeyQ 65, \
         keydown é Digit2 50, keypress é Digit2 233, keyup é Digit2 50, \
         keydown \\ Digit8 56, keypress \\ Digit8 92, keyup \\ Digit8 56, \
         keydown b  66, keypress b  98, keyup b  66",
    )
}

fn editing_commands_work_on_the_selection(session: &mut Session) -> Outcome {
    let html = format!("{FIELD} t.oninput = () => say(`[${{t.value}}]`);</script>");
    let tab = session.show("/edit", &html)?;
    session.type_text(tab, "ab");
    session.title(tab, "[ab]")?;
    let steps = [
        (EditCommand::SelectAll, None),
        (EditCommand::Copy, None),
        (EditCommand::Delete, Some("[]")),
        (EditCommand::PasteAsPlainText, Some("[ab]")),
        (EditCommand::SelectAll, None),
        (EditCommand::Cut, Some("[]")),
        (EditCommand::Paste, Some("[ab]")),
        (EditCommand::Paste, Some("[abab]")),
        (EditCommand::Undo, Some("[ab]")),
        (EditCommand::Redo, Some("[abab]")),
        (EditCommand::SelectAll, None),
        (EditCommand::Delete, Some("[]")),
    ];
    for (command, expected) in steps {
        session.events.clear();
        session.request(EngineRequest::Edit { tab, command });
        if let Some(expected) = expected {
            session
                .title(tab, expected)
                .map_err(|error| format!("{command:?}: {error}"))?;
        }
    }
    Ok(())
}
