//! What pages copy, for the rest of the browser. Both are the same application for the display.

use crate::display::Display;
use crate::neighbour::{Key, Neighbour};
use crate::{COLOR, Running, choose_tabs, wait};
use solstice_storage::Directories;
use solstice_testkit::web_server::{Site, WebServer};

/// Of the page, once something was copied there.
const COPIED: [u8; 3] = [0, 255, 255];

#[test]
fn an_address_copied_in_a_page_is_pasted_in_the_command_bar() {
    let Some(display) = Display::start() else {
        eprintln!("skipped: Xvfb is not installed");
        return;
    };
    let page = "<body style='height: 100vh; background: rgb(255 0 255)'><script>
        onmousedown = () => fetch('/clicked');
        document.oncopy = event => {
            event.clipboardData.setData('text/plain', location.origin + '/copied');
            event.preventDefault();
            document.body.style.background = 'rgb(0 255 255)';
        }</script>";
    let server = WebServer::start(Site::new().page("/", page)).expect("a free port");
    let visits = |path| server.requests_for(path).len();
    let directory = tempfile::tempdir().expect("a directory");
    choose_tabs(&Directories::rooted_at(directory.path()));
    let _browser = Running::start(directory.path(), &display, &server.url("/"));
    wait("the page on the display", || display.share_of(COLOR));

    let user = Neighbour::on(&display.name()).expect("a display");
    let window = wait("the window", || user.window().expect("a display"));
    user.give_keyboard_to(window).expect("a window");
    user.click(700, 400).expect("a pointer");
    wait("the click", || (visits("/clicked") > 0).then_some(()));
    user.press(&[Key::Control, Key::C]).expect("a keyboard");
    wait("the copy", || display.share_of(COPIED));

    let page = || display.share_of(COPIED).or_else(|| display.share_of(COLOR));
    // The page speaks before Chromium does: the first attempt may come too early, and then goes to
    // the address that was there.
    wait("the address of the page", || {
        let before = visits("/");
        wait("the page alone", page);
        user.press(&[Key::Control, Key::L]).expect("a keyboard");
        // It dims the page. Until it is there, keys go to the page.
        wait("the command bar", || page().is_none().then_some(()));
        user.press(&[Key::Control, Key::V]).expect("a keyboard");
        user.press(&[Key::Enter]).expect("a keyboard");
        wait("a visit", || {
            let is_pasted = visits("/copied") > 0;
            (is_pasted || visits("/") > before).then_some(is_pasted)
        })
        .then_some(())
    });
}
