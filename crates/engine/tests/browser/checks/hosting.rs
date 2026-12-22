use super::checks;
use crate::session::{Outcome, Session, ensure};
use std::process::Command;

checks![
    unusual_functions_neither_open_a_window_nor_stop_the_page,
    a_security_key_can_be_asked_for,
];

/// Functions for which a browser usually shows something of its own.
const UNUSUAL: &[(&str, &str)] = &[
    ("printing", "print()"),
    (
        "window",
        "open('/unusual/other', '', 'width=200,height=200')",
    ),
    ("eye dropper", "new EyeDropper().open()"),
    (
        "window in the window",
        "documentPictureInPicture.requestWindow({ width: 200, height: 200 })",
    ),
    (
        "video in the window",
        "new Promise((done, failed) => {
            const canvas = document.createElement('canvas');
            canvas.getContext('2d').fillRect(0, 0, 9, 9);
            film.muted = true;
            film.srcObject = canvas.captureStream();
            film.onloadedmetadata = () => film.requestPictureInPicture().then(done, failed);
            film.play();
        })",
    ),
    (
        "stored password",
        "navigator.credentials.get({ password: true, mediation: 'required' })",
    ),
    (
        "identity",
        "navigator.credentials.get({ identity: { providers: [
        { configURL: location.origin + '/id.json', clientId: '1' }] } })",
    ),
    (
        "payment",
        "new PaymentRequest([{ supportedMethods: location.origin + '/pay' }],
            { total: { label: 'x', amount: { currency: 'EUR', value: '1' } } }).show()",
    ),
    (
        "sharing",
        "navigator.share({ title: 'x', url: location.href })",
    ),
    (
        "screen",
        "navigator.mediaDevices.getDisplayMedia({ video: true })",
    ),
    (
        "bluetooth",
        "navigator.bluetooth.requestDevice({ acceptAllDevices: true })",
    ),
    ("usb", "navigator.usb.requestDevice({ filters: [] })"),
    ("serial", "navigator.serial.requestPort()"),
    ("hid", "navigator.hid.requestDevice({ filters: [] })"),
    ("midi", "navigator.requestMIDIAccess({ sysex: true })"),
    ("idleness", "IdleDetector.requestPermission()"),
    ("fonts", "queryLocalFonts()"),
    ("screens", "getScreenDetails()"),
    (
        "protocol",
        "navigator.registerProtocolHandler('web+x', location.origin + '/?%s')",
    ),
    ("pointer", "document.body.requestPointerLock()"),
    ("keyboard", "navigator.keyboard.lock()"),
    ("speech", "new webkitSpeechRecognition().start()"),
    (
        "speaking",
        "speechSynthesis.speak(new SpeechSynthesisUtterance('x'))",
    ),
    ("cast", "new PresentationRequest('/x').start()"),
    ("remote", "film.remote.prompt()"),
    ("date", "day.showPicker()"),
    ("color", "tint.showPicker()"),
    ("installing", "navigator.install()"),
    ("model", "LanguageModel.create()"),
    (
        "translation",
        "Translator.create({ sourceLanguage: 'en', targetLanguage: 'fr' })",
    ),
];

/// How many windows are on the screen, when there is a screen and a tool to look at it.
fn windows() -> Option<usize> {
    let mut look = Command::new("xdotool");
    let output = look
        .args(["search", "--onlyvisible", "--name", ".*"])
        .output()
        .ok()?;
    let list = String::from_utf8(output.stdout).ok()?;
    crate::has_display().then(|| list.lines().count())
}

fn unusual_functions_neither_open_a_window_nor_stop_the_page(session: &mut Session) -> Outcome {
    let before = windows();
    for (index, (name, call)) in UNUSUAL.iter().enumerate() {
        let html = format!(
            "<input type=date id=day><input type=color id=tint><video id=film></video><script>
            onclick = () => {{
                const over = () => {{ document.title = 'answered'; }};
                try {{ Promise.resolve({call}).then(over, over); }} catch {{ over(); }}
                setTimeout(() => {{ document.title = 'alive'; }}, 100);
            }}</script>"
        );
        let path = format!("/unusual/{index}");
        session.prepare(&path, &html);
        // Some of them only exist where the connection is safe and the host has a name.
        let url = session.server.address("localhost", &path);
        let tab = session.show_address(&url, &path)?;
        session.click(tab, 400.0, 400.0);
        session
            .title(tab, "alive")
            .map_err(|problem| format!("{name}: {problem}"))?;
        ensure!(windows() == before, "{name}: a window opened");
        session.tidy();
    }
    Ok(())
}

/// Without hardware to talk to the page is refused, or Chromium asks for the key in a small
/// window of its own: it knows how to talk to keys, we do not. It must not survive the page.
fn a_security_key_can_be_asked_for(session: &mut Session) -> Outcome {
    let before = windows();
    let path = "/key";
    session.prepare(
        path,
        "<script>onclick = () => {
            navigator.credentials.get({ publicKey: { challenge: new Uint8Array(16) } })
                .catch(() => {});
            setTimeout(() => { document.title = 'alive'; }, 100); }</script>",
    );
    let url = session.server.address("localhost", path);
    let tab = session.show_address(&url, path)?;
    session.click(tab, 400.0, 400.0);
    session.title(tab, "alive")?;
    session.tidy();
    session.wait("the window to close", |_| {
        (windows() == before).then_some(())
    })
}
