//! Not kept: pictures to look at.
use super::scenes::*;
use crate::support::picture;
use crate::support::*;
use solstice_domain::geometry::Rect;

fn save(name: &str, image: &image::RgbaImage) {
    let folder = "/tmp/claude-0/s/204572816370/scratchpad/sidebar/shots";
    std::fs::create_dir_all(folder).unwrap();
    image.save(format!("{folder}/{name}.png")).unwrap();
}

fn sheet(name: &str, browsers: Vec<solstice_testkit::browser::Browser>) {
    let area = Rect::new(0.0, 0.0, 300.0, 800.0);
    let mut sheet = image::RgbaImage::new(600 * browsers.len() as u32, 1600);
    for (index, browser) in browsers.into_iter().enumerate() {
        let shot = crop(&picture(browser, 2.0), area, 2.0);
        image::imageops::overlay(&mut sheet, &shot, index as i64 * 600, 0);
    }
    save(name, &sheet);
}

#[test]
fn preview_sidebar() {
    sheet(
        "sidebar",
        vec![
            lived_in("first-light"),
            lived_in("moonless"),
            in_french(empty("ripe-field")),
        ],
    );
    sheet(
        "busy",
        vec![
            busy("clear-noon"),
            in_french(busy("slow-dusk")),
            busy("polar-glow"),
        ],
    );
}

fn shot(
    browser: solstice_testkit::browser::Browser,
    act: impl FnOnce(&mut Screen),
) -> image::RgbaImage {
    let pages = browser.engine().open_pages();
    let mut screen = screen(browser).scale(2.0);
    screen.ui().set_reduced_motion(true);
    act(&mut screen);
    screen.settle();
    draw(&screen, &solstice_ui::Fonts::embedded(), &pages, 2.0)
}

fn shots(name: &str, width: f32, shots: Vec<image::RgbaImage>) {
    let area = Rect::new(0.0, 0.0, width, 800.0);
    let mut sheet = image::RgbaImage::new((width * 2.0) as u32 * shots.len() as u32, 1600);
    for (index, shot) in shots.into_iter().enumerate() {
        let shot = crop(&shot, area, 2.0);
        image::imageops::overlay(&mut sheet, &shot, index as i64 * (width * 2.0) as i64, 0);
    }
    save(name, &sheet);
}

use solstice_ui::prelude::*;
use solstice_ui::testing::*;

#[test]
fn preview_hover() {
    shots(
        "hover",
        300.0,
        vec![
            shot(lived_in("first-light"), |s| {
                s.hover(role(Role::TreeItem).named("A talk about bridges"));
            }),
            shot(lived_in("moonless"), |s| {
                s.hover(role(Role::Heading).named("Today"));
            }),
            shot(lived_in("clear-noon"), |s| {
                s.hover(role(Role::Button).named("Address: journal.example.edu/articles/1865"));
            }),
        ],
    );
    shots(
        "menus",
        480.0,
        vec![
            shot(lived_in("first-light"), |s| {
                s.secondary_click(role(Role::TreeItem).named("The morning edition"));
            }),
            shot(lived_in("moonless"), |s| {
                s.secondary_click(role(Role::TreeItem).named("House hunting"));
            }),
        ],
    );
}

#[test]
fn preview_modes() {
    use super::furnished::with_sidebar;
    use solstice_application::features::sidebar::Renaming;
    let first = lived_in("first-light");
    let today = first.state().workspace.spaces()[0].today.clone();
    let (a, b) = (today[0], today[2]);
    let selected = with_sidebar(first, |sidebar| sidebar.selection = [a, b].into());
    let renaming = with_sidebar(lived_in("moonless"), |sidebar| {
        sidebar.renaming = Some(Renaming::Item(a))
    });
    let narrow = with_sidebar(in_french(lived_in("clear-noon")), |sidebar| {
        sidebar.width = 184.0
    });
    let floating = with_sidebar(in_french(lived_in("polar-glow")), |sidebar| {
        sidebar.docked = false;
        sidebar.peeking = true;
    });
    shots(
        "modes",
        300.0,
        vec![
            shot(selected, |_| {}),
            shot(renaming, |_| {}),
            shot(narrow, |_| {}),
            shot(floating, |_| {}),
        ],
    );
    let swiped = with_sidebar(worlds(5), |sidebar| sidebar.swipe = Some(100.0));
    let mut private = lived_in("slow-dusk");
    private.send(solstice_application::features::windows::WindowCommand::NewPrivate);
    shots(
        "spaces",
        300.0,
        vec![
            shot(worlds(5), |_| {}),
            shot(swiped, |_| {}),
            shot(worlds(12), |_| {}),
            shot(private, |_| {}),
        ],
    );
}
