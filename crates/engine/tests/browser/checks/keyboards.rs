//! Keyboards that are not American ones.

use super::checks;
use super::input::FIELD;
use crate::session::{Outcome, Session};
use solstice_application::ports::engine::{KeyInput, Modifiers, PageInput};
use solstice_domain::ids::TabId;

checks![
    a_key_is_named_after_what_is_written_on_it,
    the_frame_of_another_site_has_the_focus_it_is_given,
    a_foreign_key_reaches_the_frame_that_has_the_focus,
];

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

/// A frame of another site, with a field that says what happens to it. The page repeats it.
fn show_framed_field(session: &mut Session, path: &str) -> Result<TabId, String> {
    session.server.page(
        "/framed-field",
        "<input id=t onfocus='tell(`ready ${document.hasFocus()}`)' oninput='tell(t.value)'>
        <a href='/x' style='position:fixed;left:100px;top:100px;width:99px;height:99px'>a</a>
        <script>const tell = (what) => parent.postMessage(what, `*`)</script>",
    );
    let inner = session.server.address("localhost", "/framed-field");
    let html = format!(
        "<iframe src='{inner}' style='position:fixed;left:0;top:0;width:300px;height:200px'>
        </iframe><script>onmessage = ({{ data }}) => document.title = `heard ${{data}}`</script>"
    );
    let tab = session.show(path, &html)?;
    session.reach_link(tab, 150.0, 150.0)?;
    session.click(tab, 60.0, 20.0);
    Ok(tab)
}

/// Without it, a field has neither its caret nor its colours.
fn the_frame_of_another_site_has_the_focus_it_is_given(session: &mut Session) -> Outcome {
    let tab = show_framed_field(session, "/around-field")?;
    session.title(tab, "heard ready true")
}

fn a_foreign_key_reaches_the_frame_that_has_the_focus(session: &mut Session) -> Outcome {
    let tab = show_framed_field(session, "/around-azerty")?;
    session.title(tab, "heard ready true")?;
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
         keydown b 66, keypress b 98, keyup b 66",
    )
}
