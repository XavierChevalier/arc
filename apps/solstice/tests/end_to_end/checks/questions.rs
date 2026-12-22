//! What pages ask, and what the browser asks about them.

use crate::act::launch;
use crate::elements::{Query, button, role, tab};
use crate::page::{Color, paper, sheet};
use crate::session::has_display;
use crate::theater::NOTE;
use solstice_testkit::web_server::Site;
use solstice_ui::accesskit::Role;
use solstice_ui::input::{Key, Modifiers};
use std::path::Path;

const DUNE: Color = [220, 180, 110];

fn question(title: &str) -> Query {
    role(Role::AlertDialog).named(title)
}

pub(crate) fn a_page_gets_the_answer_typed_in_its_dialog(directory: &Path) {
    let script =
        "<div class=all onclick=\"document.title = prompt('Your name?', 'Ada')\">ask</div>";
    let site = Site::new().page("/", paper("Dune", DUNE, script));
    let mut session = launch(directory, site);
    session.visit("/", "Dune");
    session.click_page(200.0, 200.0);
    session.find("Your name?");
    session.type_text("Grace");
    session.push("OK");
    session.wait_for_page("Grace");
    session.quit();
}

/// The library that lays texts out panics on such letters, and pages choose their words.
pub(crate) fn strange_words_of_a_page_do_not_harm_the_browser(directory: &Path) {
    let script = "<div class=all onclick=\"document.title = 'a\\u2029\\u05d0';
        document.title = confirm('b\\u2029\\u05d0') ? 'Survived' : 'Refused'\">ask</div>";
    let site = Site::new().page("/", paper("Dune", DUNE, script));
    let mut session = launch(directory, site);
    session.visit("/", "Dune");
    session.click_page(200.0, 200.0);
    session.push("OK");
    session.wait_for_page("Survived");
    session.quit();
}

pub(crate) fn a_page_knows_whether_the_user_agreed(directory: &Path) {
    let script = "<div class=all onclick=\"document.title = confirm('Really?') ? 'yes' : 'no'\">
        ask</div>";
    let site = Site::new().page("/", paper("Dune", DUNE, script));
    let mut session = launch(directory, site);
    session.visit("/", "Dune");
    for (answer, title) in [("Cancel", "no"), ("OK", "yes")] {
        session.click_page(200.0, 200.0);
        session.find("Really?");
        session.push(answer);
        session.wait_for_page(title);
    }
    session.quit();
}

pub(crate) fn a_permission_is_asked_once_and_remembered(directory: &Path) {
    if !has_display() {
        println!("{NOTE}skipped: Chromium refuses permissions by itself without a display");
        return;
    }
    let script = "<div class=all onclick=\"Notification.requestPermission()
        .then(answer => document.title = answer)\">ask</div>";
    let site = Site::new().page("/", paper("Dune", DUNE, script)).page(
        "/later",
        paper(
            "",
            DUNE,
            "<script>document.title = Notification.permission</script>",
        ),
    );
    let mut session = launch(directory, site);
    session.visit("/", "Dune");
    session.click_page(200.0, 200.0);
    session.find(question("127.0.0.1 would like to"));
    session.find("send you notifications");
    session.push("Always allow");
    session.wait_for_page("granted");
    session.visit("/later", "granted");
    session.quit();
}

pub(crate) fn a_page_with_unsaved_work_is_not_closed_without_asking(directory: &Path) {
    let script = "<textarea class=all oninput='onbeforeunload = event => event.preventDefault()'
        autofocus></textarea>";
    let site = Site::new().page("/", paper("Letter", DUNE, script));
    let mut session = launch(directory, site);
    session.visit("/", "Letter");
    session.click_page(200.0, 200.0);
    session.type_text("Dear");
    session.press(Modifiers::CONTROL, 'w');
    session.find(question("Close this tab?"));
    session.push("Stay");
    session.wait_until_gone(question("Close this tab?"));
    session.always("the letter is open", |session| {
        session.exists(tab("Letter"))
    });
    session.press(Modifiers::CONTROL, 'w');
    session.find(question("Close this tab?"));
    session.push("Close tab");
    session.wait_until_gone(tab("Letter"));
    session.quit();
}

pub(crate) fn the_browser_does_not_quit_on_unsaved_work_without_asking(directory: &Path) {
    let script = "<textarea class=all autofocus oninput='document.title = value;
        onbeforeunload = event => event.preventDefault()'></textarea>";
    let site = Site::new()
        .page("/letter", paper("Letter", DUNE, script))
        .page("/map", sheet("Map", DUNE));
    let mut session = launch(directory, site);
    session.visit("/letter", "Letter");
    session.click_page(200.0, 200.0);
    session.type_text("Dear");
    session.wait_for_page("Dear");
    session.visit("/map", "Map");

    // The map has nothing to lose and goes; the letter comes from the background to ask.
    session.press(Modifiers::CONTROL, 'q');
    session.find(question("Quit now?"));
    session.push("Stay");
    session.wait_until_gone(question("Quit now?"));
    session.wait_for_page("Dear");
    session.click_page(200.0, 200.0);
    session.type_text("!");
    session.wait("the letter to go on", |session| {
        let title = &session.live_page()?.title;
        (title.contains('!') && title.contains("Dear")).then_some(())
    });
    session.click(tab("Map"));
    session.wait_for_page("Map");
    assert!(!session.browser.host.has_quit);

    session.press(Modifiers::CONTROL, 'q');
    session.find(question("Quit now?"));
    session.push("Quit");
    session.wait("the end", |session| {
        session.browser.host.has_quit.then_some(())
    });
    session.quit();
}

pub(crate) fn a_protected_page_opens_with_the_right_password(directory: &Path) {
    let site = Site::new()
        .page("/private/", sheet("Vault", DUNE))
        .protected("/private/", "archives", "ada", "lovelace");
    let mut session = launch(directory, site);
    let address = session.server.url("/private/");
    session.open(&address);
    session.find(role(Role::AlertDialog).containing("Sign in to 127.0.0.1"));
    session.type_text("ada");
    session.press_key(Key::Tab);
    session.type_text("lovelace");
    session.click(button("Sign in"));
    session.wait_for_page("Vault");
    session.quit();
}

/// Its title tells who signs in, and how long the password is.
const LOGIN: &str = "<style>input { position: fixed; left: 0; width: 100%; height: 100px }</style>
    <form onsubmit=\"event.preventDefault(); location = '/in'\">
        <input id=who autocomplete=username style='top: 0'>
        <input id=secret type=password style='top: 100px'><button hidden></button>
    </form>
    <script>oninput = () => document.title = `${who.value} ${secret.value.length}`</script>";

pub(crate) fn another_account_of_a_site_can_be_chosen(directory: &Path) {
    let site = Site::new()
        .page("/login", paper("Sign in", DUNE, LOGIN))
        .page("/in", sheet("Welcome", DUNE));
    let mut session = launch(directory, site);
    let accounts = [
        ("ada", "lovelace", "Sign in"),
        // By then the form is filled with the first account.
        ("grace", "hopper", "ada 8"),
    ];
    for ((name, password, before), count) in accounts.into_iter().zip(1..) {
        session.visit("/login", before);
        session.click_page(200.0, 50.0);
        session.press(Modifiers::CONTROL, 'a');
        session.type_text(name);
        session.press_key(Key::Tab);
        session.type_text(password);
        session.press_key(Key::Enter);
        session.wait_for_page("Welcome");
        session.find(question("Save this password?"));
        session.push("Save");
        session.wait("the password is in the vault", |session| {
            let known = session.state().vault.credentials.len();
            (known == count).then_some(())
        });
    }
    session.visit("/login", "grace 6");
    session.push("Passwords saved for this site");
    session.click(role(Role::MenuItem).named("ada"));
    session.wait_for_page("ada 8");
    session.quit();
}
