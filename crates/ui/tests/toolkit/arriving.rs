//! Elements that come among others, or in place of another.

use solstice_ui::prelude::*;
use solstice_ui::testing::{Harness, key};

/// Panes that share the window, under a sheet that floats.
#[derive(Clone, Debug, Default)]
struct Desk {
    panes: Vec<u64>,
    stacked: bool,
    floating: Option<u64>,
}

fn desk(state: &Desk) -> Element<()> {
    let panes = state.panes.iter().map(|id| {
        column()
            .key(("pane", *id))
            .fill_space()
            .glide(motion::SIDEBAR)
            .succeed(("sheet", *id))
            .child(page_surface(*id).key(("page", *id)).full())
    });
    let direction = if state.stacked {
        Direction::Column
    } else {
        Direction::Row
    };
    let sheet = state.floating.map(|id| {
        row()
            .key(("sheet", id))
            .absolute()
            .left(100.0)
            .top(50.0)
            .size(400.0, 300.0)
            .exit(Presence::fade().scale(0.8), motion::PANELS)
    });
    let panes = row()
        .full()
        .align(Align::Stretch)
        .direction(direction)
        .children(panes);
    column().full().child(panes).children(sheet)
}

fn screen(state: Desk) -> Harness<Desk, ()> {
    let mut screen = Harness::new(state, desk).size(800.0, 600.0);
    screen.settle();
    screen
}

fn with(panes: &[u64]) -> Desk {
    Desk {
        panes: panes.to_vec(),
        ..Desk::default()
    }
}

fn pane(screen: &Harness<Desk, ()>, id: u64) -> Rect {
    screen.bounds(key(("pane", id)))
}

#[test]
fn a_pane_opens_as_the_other_makes_room() {
    let mut screen = screen(with(&[1]));
    screen.set(|desk| desk.panes.push(2));
    let (old, new) = (pane(&screen, 1), pane(&screen, 2));
    assert!(old.width > 790.0 && new.width < 10.0, "{old:?} {new:?}");
    for _ in 0..20 {
        screen.advance(16.0);
        let (old, new) = (pane(&screen, 1), pane(&screen, 2));
        assert!((new.x - old.right()).abs() < 1.5, "{old:?} {new:?}");
        assert!((new.right() - 800.0).abs() < 1.5, "{new:?}");
    }
    screen.settle();
    assert!((pane(&screen, 2).width - 400.0).abs() < 0.01);
}

#[test]
fn a_page_covers_its_pane_while_it_moves() {
    let mut screen = screen(with(&[1]));
    let page = |screen: &Harness<Desk, ()>, id: u64| screen.bounds(key(("page", id)));
    // Room is made on its right: nothing may show there before the other pane comes.
    screen.set(|desk| desk.panes.push(2));
    for _ in 0..20 {
        let (pane, page) = (pane(&screen, 1), page(&screen, 1));
        assert!((page.x - pane.x).abs() < 1.5 && page.right() >= pane.right() - 1.0);
        screen.advance(16.0);
    }
    screen.settle();
    assert_eq!(page(&screen, 1), pane(&screen, 1));
    // Given the whole place, it is drawn at its last size at once.
    screen.set(|desk| desk.panes.truncate(1));
    assert!((page(&screen, 1).width - 800.0).abs() < 1.5);
}

#[test]
fn a_pane_that_comes_first_opens_from_the_other_side() {
    let mut screen = screen(with(&[1]));
    screen.set(|desk| desk.panes.insert(0, 2));
    let new = pane(&screen, 2);
    assert!(new.x < 1.0 && new.width < 10.0, "{new:?}");
}

#[test]
fn a_pane_below_opens_upwards() {
    let mut screen = screen(Desk {
        stacked: true,
        ..with(&[1])
    });
    screen.set(|desk| desk.panes.push(2));
    let new = pane(&screen, 2);
    assert!(new.y > 590.0 && new.width > 790.0, "{new:?}");
}

#[test]
fn what_replaces_everything_is_there_at_once() {
    let mut screen = screen(with(&[1]));
    screen.set(|desk| desk.panes = vec![2]);
    assert!((pane(&screen, 2).width - 800.0).abs() < 0.01);
    assert!(screen.is_idle());
}

#[test]
fn a_successor_starts_from_the_place_of_what_it_replaces() {
    let mut screen = screen(Desk {
        floating: Some(2),
        ..with(&[1])
    });
    let sheet = screen.bounds(key(("sheet", 2)));
    screen.set(|desk| *desk = with(&[2]));
    let start = pane(&screen, 2);
    assert!((start.x - sheet.x).abs() < 1.5 && (start.width - sheet.width).abs() < 1.5);
    screen.advance(60.0);
    let between = pane(&screen, 2);
    assert!(between.x < sheet.x - 1.0 && between.width > sheet.width + 1.0);
    screen.settle();
    assert!((pane(&screen, 2).width - 800.0).abs() < 0.01);
}

#[test]
fn what_has_a_successor_does_not_linger() {
    let mut screen = screen(Desk {
        floating: Some(2),
        ..with(&[1])
    });
    screen.set(|desk| *desk = with(&[2]));
    screen.advance(16.0);
    let left = screen.dump_layout();
    assert!(!left.contains("sheet"), "{left}");
}

#[test]
fn less_motion_opens_panes_at_once() {
    let mut screen = screen(with(&[1]));
    screen.ui().set_reduced_motion(true);
    screen.set(|desk| desk.panes.push(2));
    assert!((pane(&screen, 2).width - 400.0).abs() < 0.01);
    assert!(screen.is_idle());
}
