use super::checks;
use crate::session::{Outcome, SKIPPED, Session, ensure};
use std::io::ErrorKind;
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

/// How many windows are on the screen. Not being able to look is not the same as seeing none.
fn windows() -> Result<usize, String> {
    let is_set = |name| std::env::var_os(name).is_some();
    // Where there are both, Chromium prefers Wayland, whose windows nobody else sees.
    if !is_set("DISPLAY") || is_set("WAYLAND_DISPLAY") {
        return Err(format!("{SKIPPED}: needs a screen of X alone"));
    }
    let mut look = Command::new("xdotool");
    let look = look.args(["search", "--onlyvisible", "--name", ".*"]);
    let seen = look.output().map_err(|error| match error.kind() {
        ErrorKind::NotFound => format!("{SKIPPED}: needs xdotool"),
        _ => error.to_string(),
    })?;
    // It also fails when it finds nothing, but then without a word.
    let complaint = String::from_utf8_lossy(&seen.stderr);
    ensure!(
        seen.status.success() || complaint.is_empty(),
        "xdotool cannot see the screen: {complaint}"
    );
    Ok(String::from_utf8_lossy(&seen.stdout).lines().count())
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
        if let Ok(before) = before {
            let now = windows()?;
            ensure!(now == before, "{name}: {now} windows instead of {before}");
        }
        session.tidy();
    }
    // The pages went on. Where nobody can look, that does not tell whether a window opened.
    before.map(|_| ())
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
    // The page went on, whether or not there is a way to see the window.
    let before = before?;
    session.wait("the window to close", |_| {
        windows().is_ok_and(|now| now == before).then_some(())
    })
}
