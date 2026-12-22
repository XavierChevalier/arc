//! Going from page to page.

use crate::act::launch;
use crate::elements::{button, role, tab};
use crate::page::{Color, page, paper, sheet};
use crate::session::Session;
use solstice_testkit::web_server::{Response, Site, WebServer};
use solstice_ui::accesskit::Role;
use solstice_ui::input::{Key, Modifiers, PointerButton};
use std::io::Cursor;
use std::path::Path;

const LAGOON: Color = [0, 160, 170];
const MEADOW: Color = [90, 170, 40];
const MAGENTA: Color = [255, 0, 255];

pub(crate) fn an_address_typed_in_the_command_bar_shows_the_page(directory: &Path) {
    let site = Site::new().page("/", sheet("Lagoon", LAGOON));
    let mut session = launch(directory, site);
    session.visit("/", "Lagoon");
    session.wait_for_color(LAGOON);
    let address = session.shown_address();
    assert!(address.starts_with("127.0.0.1"), "{address}");
    session.quit();
}

fn two_pages() -> Site {
    let way = "<a class=all href=/meadow>on</a>";
    Site::new()
        .page("/lagoon", paper("Lagoon", LAGOON, way))
        .page("/meadow", sheet("Meadow", MEADOW))
}

pub(crate) fn back_and_forward_walk_through_the_pages_of_a_tab(directory: &Path) {
    let mut session = launch(directory, two_pages());
    session.visit("/lagoon", "Lagoon");
    session.click_page(100.0, 100.0);
    session.wait_for_page("Meadow");
    session.wait_for_color(MEADOW);
    session.push("Back");
    session.wait_for_page("Lagoon");
    session.wait_for_color(LAGOON);
    session.push("Forward");
    session.wait_for_page("Meadow");
    // The buttons on the side of a mouse do the same.
    session.press_button(PointerButton::Back);
    session.wait_for_page("Lagoon");
    session.quit();
}

pub(crate) fn a_link_pressed_with_the_wheel_waits_in_the_sidebar(directory: &Path) {
    let mut session = launch(directory, two_pages());
    session.visit("/lagoon", "Lagoon");
    session.click_page_with(100.0, 100.0, PointerButton::Middle);
    session.find(tab("Meadow"));
    session.wait_for_page("Lagoon");
    session.click(tab("Meadow"));
    session.wait_for_page("Meadow");
    session.wait_for_color(MEADOW);
    session.quit();
}

pub(crate) fn a_link_to_a_new_window_opens_a_tab_in_front(directory: &Path) {
    let way = "<a class=all target=_blank href=/meadow>on</a>";
    let site = Site::new()
        .page("/lagoon", paper("Lagoon", LAGOON, way))
        .page("/meadow", sheet("Meadow", MEADOW));
    let mut session = launch(directory, site);
    session.visit("/lagoon", "Lagoon");
    session.click_page(100.0, 100.0);
    session.wait_for_page("Meadow");
    session.wait_for_color(MEADOW);
    assert!(session.find(tab("Meadow")).is_selected);
    assert!(!session.find(tab("Lagoon")).is_selected);
    session.quit();
}

/// A PNG file of a single colour.
fn icon([red, green, blue]: Color) -> Vec<u8> {
    let picture = image::RgbImage::from_pixel(32, 32, image::Rgb([red, green, blue]));
    let mut png = Cursor::new(Vec::new());
    let written = picture.write_to(&mut png, image::ImageFormat::Png);
    written.expect("a picture");
    png.into_inner()
}

pub(crate) fn the_icon_of_a_site_appears_in_its_row(directory: &Path) {
    let link = "<link rel=icon type=image/png href=/icon.png>";
    let site = Site::new()
        .page("/", paper("Lagoon", LAGOON, link))
        .fixed("/icon.png", Response::bytes("image/png", icon(MAGENTA)));
    let mut session = launch(directory, site);
    session.visit("/", "Lagoon");
    let row = session.find(tab("Lagoon")).bounds;
    session.wait("the icon in the sidebar", |session| {
        session.shows_color(row, MAGENTA).then_some(())
    });
    session.quit();
}

pub(crate) fn words_are_found_in_a_page_one_after_the_other(directory: &Path) {
    let words = "<p>one lantern<p>two lanterns<p>three lanterns";
    let site = Site::new().page("/", paper("Lagoon", LAGOON, words));
    let mut session = launch(directory, site);
    session.visit("/", "Lagoon");
    session.press(Modifiers::CONTROL, 'f');
    let field = || role(Role::TextInput).named("Find in page");
    session.find(field());
    session.type_text("lantern");
    session.find("1 of 3");
    session.press_key(Key::Enter);
    session.find("2 of 3");
    session.push("Previous match");
    session.find("1 of 3");
    session.press_key(Key::Escape);
    session.wait_until_gone(field());
    session.wait("the keyboard back in the page", |session| {
        let elements = session.elements();
        (elements.focused()?.role == Role::WebView).then_some(())
    });
    session.quit();
}

pub(crate) fn a_page_grows_and_comes_back_to_its_size(directory: &Path) {
    let script = "<script>const say = () => document.title = `at ${devicePixelRatio}`;
        addEventListener('resize', say); say()</script>";
    let site = Site::new().page("/", paper("", LAGOON, script));
    let mut session = launch(directory, site);
    session.visit("/", "at 1");
    session.press(Modifiers::CONTROL, '+');
    let larger = session.wait("a larger page", |session| {
        let title = session.live_page()?.title.strip_prefix("at ")?.to_owned();
        title.parse::<f32>().ok().filter(|scale| *scale > 1.0)
    });
    assert!(larger < 1.5, "{larger}");
    session.press(Modifiers::CONTROL, '0');
    session.wait_for_page("at 1");
    session.quit();
}

pub(crate) fn what_is_typed_goes_to_the_field_of_the_page(directory: &Path) {
    let form =
        "<form action=/found><input name=q autofocus oninput='document.title = value'></form>";
    let site = Site::new()
        .page("/", paper("Search", LAGOON, form))
        .page("/found", sheet("Found", MEADOW));
    let mut session = launch(directory, site);
    session.visit("/", "Search");
    session.type_text("blue heron");
    session.wait_for_page("blue heron");
    session.press_key(Key::Enter);
    session.wait_for_page("Found");
    let asked = session.server.requests_for("/found");
    assert_eq!(asked[0].query, "q=blue+heron");
    session.quit();
}

pub(crate) fn the_choices_of_a_page_are_drawn_over_it(directory: &Path) {
    let list = "<style>select { position: fixed; left: 40px; top: 10px; width: 300px;
        height: 30px } option { background: rgb(255 0 255) }</style>
        <select onchange='document.title = value'><option>first<option>second</select>";
    let site = Site::new().page("/", paper("Choices", LAGOON, list));
    let mut session = launch(directory, site);
    session.visit("/", "Choices");
    session.wait_for_color(LAGOON);
    session.click_page(100.0, 25.0);
    let area = session.find(page()).bounds;
    session.wait("the list", |session| {
        session.shows_color(area, MAGENTA).then_some(())
    });
    session.press_key(Key::ArrowDown);
    session.press_key(Key::Enter);
    session.wait_for_page("second");
    session.quit();
}

pub(crate) fn a_page_that_cannot_be_reached_says_so(directory: &Path) {
    let mut session = launch(directory, Site::new());
    // Nobody listens there any more.
    let gone = WebServer::start(Site::new()).expect("a free port").url("/");
    session.open(&gone);
    session.find("127.0.0.1 does not answer");
    session.find(button("Try again"));
    session.quit();
}

fn commands(session: &mut Session) {
    session.press(Modifiers::CONTROL, 't');
    session.find(role(Role::Dialog).named("Command bar"));
}

pub(crate) fn a_page_already_seen_is_proposed_by_the_command_bar(directory: &Path) {
    let mut session = launch(directory, two_pages());
    session.visit("/meadow", "Meadow");
    session.press(Modifiers::CONTROL, 'w');
    session.wait_until_gone(tab("Meadow"));
    commands(&mut session);
    session.type_text("mead");
    let row = role(Role::ListBoxOption).containing("Meadow");
    session.click(row);
    session.wait_for_page("Meadow");
    session.quit();
}
