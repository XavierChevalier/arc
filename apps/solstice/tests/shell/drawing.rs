//! When windows are drawn, and what is on them.

use crate::support::{Bench, Sheet};
use solstice_app::WindowInput;
use solstice_app::headless::Headless;
use solstice_application::features::sidebar::SidebarCommand;
use solstice_application::ports::engine::{EngineEvent, EngineRequest, FrameLayer};
use solstice_domain::geometry::{Rect, Size};
use solstice_domain::ids::TabId;
use solstice_ui::Wake;
use solstice_ui::scene::{Command, Fill};
use solstice_views::Look;

const PAGE: &str = "https://example.com/";
const RED: [u8; 4] = [0, 0, 255, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];

fn sheet(tab: TabId, color: [u8; 4]) -> Sheet {
    let layer = FrameLayer::View;
    Sheet { tab, layer, color }
}

impl Bench {
    fn show(&mut self, sheet: Sheet) {
        self.engine.borrow_mut().sheets.push(sheet);
        self.settle();
    }

    /// Red, green, blue, at a place of the window.
    fn pixel(&self, x: f32, y: f32) -> [u8; 3] {
        let picture = self.frame().picture.as_ref().unwrap();
        let index = (y as usize * picture.width as usize + x as usize) * 4;
        [
            picture.data[index],
            picture.data[index + 1],
            picture.data[index + 2],
        ]
    }
}

#[test]
fn nothing_is_drawn_while_nothing_happens() {
    let mut bench = Bench::new();
    bench.open(PAGE);
    bench.run(2_000);
    let paints = bench.frame().paints;
    bench.run(60_000);
    assert_eq!(bench.frame().paints, paints);
    assert!(matches!(bench.browser.shell.next_turn(), Wake::At(_)));
}

/// The toolkit has a plain look of its own, for whoever does not choose one.
#[test]
fn a_tooltip_has_the_colours_of_its_window() {
    let mut bench = Bench::new();
    let tab = bench.open(PAGE);
    bench.report(EngineEvent::TooltipChanged {
        tab,
        text: Some("A tram".into()),
    });
    let center = bench.place_of(tab).center();
    bench.hover(center.x, center.y);
    bench.run(2_000);
    let palette = bench.browser.shell.state().palette(bench.window());
    let panel = Look::new(palette).tokens.colors.panel;
    // Nothing is painted above a tooltip.
    let commands = bench.frame().scene.commands.iter();
    let mut front = commands.filter_map(|command| match command {
        Command::Quad(quad) => Some(&quad.fill),
        _ => None,
    });
    assert_eq!(front.next_back(), Some(&Fill::Solid(panel)));
}

#[test]
fn a_page_is_on_screen_as_soon_as_it_is_painted() {
    let Some(mut bench) = Bench::with_screen() else {
        return;
    };
    let tab = bench.open(PAGE);
    let place = bench.place_of(tab);
    bench.show(sheet(tab, RED));
    let center = place.center();
    assert_eq!(bench.pixel(center.x, center.y), [255, 0, 0]);
    assert_eq!(bench.pixel(1.0, 1.0), bench.pixel(1.0, 3.0));
    assert_ne!(bench.pixel(1.0, 1.0), [255, 0, 0]);

    bench.show(sheet(tab, GREEN));
    assert_eq!(bench.pixel(center.x, center.y), [0, 255, 0]);
}

#[test]
fn a_drop_down_appears_over_its_page_and_goes_away() {
    let Some(mut bench) = Bench::with_screen() else {
        return;
    };
    let tab = bench.open(PAGE);
    let place = bench.place_of(tab);
    bench.show(sheet(tab, RED));
    let menu = |place| Sheet {
        tab,
        layer: FrameLayer::Popup(place),
        color: GREEN,
    };
    bench.show(menu(Some(Rect::new(40.0, 40.0, 100.0, 60.0))));
    let at = |x: f32, y: f32| (place.x + x, place.y + y);
    let (inside, outside) = (at(90.0, 70.0), at(200.0, 70.0));
    assert_eq!(bench.pixel(inside.0, inside.1), [0, 255, 0]);
    assert_eq!(bench.pixel(outside.0, outside.1), [255, 0, 0]);

    bench.show(menu(None));
    assert_eq!(bench.pixel(inside.0, inside.1), [255, 0, 0]);
}

#[test]
fn a_page_out_of_sight_does_not_make_the_window_draw() {
    let Some(mut bench) = Bench::with_screen() else {
        return;
    };
    let hidden = bench.open(PAGE);
    let shown = bench.open("https://example.org/");
    bench.run(2_000);
    let paints = bench.frame().paints;
    bench.show(sheet(hidden, RED));
    assert_eq!(bench.frame().paints, paints);
    bench.show(sheet(shown, RED));
    assert_eq!(bench.frame().paints, paints + 1);
}

#[test]
fn a_covered_window_waits_to_be_uncovered() {
    let Some(mut bench) = Bench::with_screen() else {
        return;
    };
    let tab = bench.open(PAGE);
    bench.run(2_000);
    let window = bench.window_id();
    let paints = bench.frame().paints;
    let cover = |bench: &mut Bench, covered| {
        let browser = &mut bench.browser;
        let input = WindowInput::Covered(covered);
        browser.shell.input(&mut browser.host, window, input);
    };
    cover(&mut bench, true);
    bench.show(sheet(tab, RED));
    // Some systems ask for a picture of windows that nobody sees.
    let Headless { shell, host } = &mut bench.browser;
    shell.draw(host, window);
    assert_eq!(bench.frame().paints, paints);
    cover(&mut bench, false);
    bench.settle();
    assert_eq!(bench.frame().paints, paints + 1);
}

fn tell(bench: &mut Bench, input: WindowInput) {
    let window = bench.window_id();
    let browser = &mut bench.browser;
    browser.shell.input(&mut browser.host, window, input);
}

/// Which pages were shown and hidden since the last call.
fn visibility(bench: &Bench) -> Vec<(TabId, bool)> {
    let requests = bench.take_requests().into_iter();
    requests
        .filter_map(|request| match request {
            EngineRequest::SetVisible { tab, visible } => Some((tab, visible)),
            _ => None,
        })
        .collect()
}

#[test]
fn pages_of_a_covered_window_are_told_that_nobody_sees_them() {
    let mut bench = Bench::new();
    let tab = bench.open(PAGE);
    visibility(&bench);
    tell(&mut bench, WindowInput::Covered(true));
    assert_eq!(visibility(&bench), [(tab, false)]);
    tell(&mut bench, WindowInput::Covered(false));
    assert_eq!(visibility(&bench), [(tab, true)]);
}

#[test]
fn a_window_the_system_gives_no_frame_is_seen_by_nobody() {
    let mut bench = Bench::new();
    let tab = bench.open(PAGE);
    visibility(&bench);
    let title = "Something to draw".into();
    bench.report(EngineEvent::TitleChanged { tab, title });
    let turn = |bench: &mut Bench, millis| {
        let Headless { shell, host } = &mut bench.browser;
        host.clock.advance(millis);
        shell.engine_wants(host.clock.time());
        shell.turn(host);
    };
    turn(&mut bench, 0);
    turn(&mut bench, 900);
    assert_eq!(visibility(&bench), []);
    turn(&mut bench, 200);
    assert_eq!(visibility(&bench), [(tab, false)]);
    // The frame comes at last.
    bench.browser.step();
    assert_eq!(visibility(&bench), [(tab, true)]);
}

#[test]
fn a_window_that_moves_is_drawn_once_per_picture_of_the_screen() {
    let mut bench = Bench::new();
    bench.open(PAGE);
    tell(&mut bench, WindowInput::Refresh { hertz: 50.0 });
    bench.settle();
    let paints = bench.frame().paints;
    let window = bench.window_id();
    let Headless { shell, host } = &mut bench.browser;
    shell.command(host, window, SidebarCommand::Toggle.into());
    for _ in 0..150 {
        bench.browser.step();
        bench.browser.host.clock.advance(1);
    }
    let drawn = bench.frame().paints - paints;
    // Seven pictures and a half of the screen; one may be ready a little early.
    assert!((7..=11).contains(&drawn), "{drawn} times");
}

#[test]
fn pages_are_painted_at_the_rate_of_the_screen() {
    let mut bench = Bench::new();
    bench.open(PAGE);
    tell(&mut bench, WindowInput::Refresh { hertz: 119.88 });
    assert_eq!(bench.script().frame_rate, 120);
    tell(&mut bench, WindowInput::Refresh { hertz: 0.0 });
    assert_eq!(bench.script().frame_rate, 120);
    tell(&mut bench, WindowInput::Refresh { hertz: 60.0 });
    assert_eq!(bench.script().frame_rate, 60);
}

#[test]
fn after_the_loss_of_the_graphics_device_pages_paint_themselves_again() {
    let Some(mut bench) = Bench::with_screen() else {
        return;
    };
    let tab = bench.open(PAGE);
    bench.show(sheet(tab, RED));
    bench.take_requests();
    bench.browser.host.loses_device = true;
    bench.show(sheet(tab, GREEN));
    assert_eq!(visibility(&bench), [(tab, false), (tab, true)]);

    bench.show(sheet(tab, GREEN));
    let center = bench.place_of(tab).center();
    assert_eq!(bench.pixel(center.x, center.y), [0, 255, 0]);
}

#[test]
fn a_page_follows_the_size_and_the_scale_of_its_window() {
    let mut bench = Bench::new();
    let tab = bench.open(PAGE);
    bench.take_requests();
    let window = bench.window_id();
    bench
        .browser
        .resize(window, Size::new(1_600.0, 1_000.0), 2.0);
    bench.settle();
    let place = bench.place_of(tab);
    let resized = EngineRequest::Resize {
        tab,
        size: Size::new(place.width, place.height),
        scale: 2.0,
    };
    assert!(bench.take_requests().contains(&resized));
    assert!(place.right() > 1_500.0);
}

#[test]
fn the_engine_works_often_while_things_happen_seldom_at_rest_and_when_it_asks() {
    let mut bench = Bench::new();
    let tab = bench.open(PAGE);
    let calls = |bench: &mut Bench, millis| {
        let before = bench.script().pumps;
        bench.run(millis);
        bench.script().pumps - before
    };
    let at_rest = calls(&mut bench, 10_000);
    assert!((8..=12).contains(&at_rest), "{at_rest} calls");
    let title = "Something new".into();
    bench.report(EngineEvent::TitleChanged { tab, title });
    let now = bench.browser.host.clock.time();
    bench.browser.shell.engine_wants(now);
    let busy = calls(&mut bench, 960);
    assert!((20..=33).contains(&busy), "{busy} calls");
    bench.settle();

    // Its regular turn is over; it wants another one.
    bench.browser.step();
    let now = bench.browser.host.clock.time();
    bench.browser.shell.engine_wants(now);
    assert_eq!(bench.browser.shell.next_turn(), Wake::At(now));
}

#[test]
fn the_buttons_of_the_system_leave_with_the_part_of_the_interface_they_lie_on() {
    let mut bench = Bench::new();
    bench.open(PAGE);
    assert!(bench.frame().system_buttons);
    let window = bench.window_id();
    for shown in [false, true] {
        let Headless { shell, host } = &mut bench.browser;
        shell.command(host, window, SidebarCommand::Toggle.into());
        bench.settle();
        assert_eq!(bench.frame().system_buttons, shown);
    }
}

#[test]
fn an_explanation_has_the_colours_of_the_window() {
    let Some(mut bench) = Bench::with_screen() else {
        return;
    };
    bench.open(PAGE);
    // The button that loads the page again.
    let window = bench.window().sidebar.width;
    bench.hover(window - 24.0, 22.0);
    // Between the edge of the explanation and its words.
    let margin = (window - 24.0, 46.0);
    let before = bench.pixel(margin.0, margin.1);
    bench.run(1_000);
    let after = bench.pixel(margin.0, margin.1);
    assert_ne!(before, after, "nothing is explained there");
    assert!(
        after.iter().all(|part| *part > 180),
        "dark by day: {after:?}"
    );
}
