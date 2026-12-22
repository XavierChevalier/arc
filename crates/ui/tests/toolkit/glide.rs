//! Siblings that make room for one another.

use proptest::prelude::*;
use solstice_ui::prelude::*;
use solstice_ui::testing::{Harness, key};

#[derive(Clone, Debug)]
struct List {
    rows: Vec<u64>,
    padding: f32,
}

fn list(state: &List) -> Element<()> {
    let rows = state.rows.iter().map(|id| {
        row()
            .key(("row", *id))
            .height(30.0)
            .shrink(0.0)
            .glide(motion::ROWS)
            .child(row().key("inside").square(10.0))
    });
    column().padding_top(state.padding).children(rows)
}

fn screen(rows: &[u64]) -> Harness<List, ()> {
    Harness::new(
        List {
            rows: rows.to_vec(),
            padding: 0.0,
        },
        list,
    )
}

fn top(screen: &Harness<List, ()>, id: u64) -> f32 {
    screen.bounds(key(("row", id))).y
}

#[test]
fn rows_glide_to_their_new_order() {
    let mut screen = screen(&[1, 2, 3]);
    screen.set(|list| list.rows = vec![3, 1, 2]);
    assert!(
        (top(&screen, 3) - 60.0).abs() < 1.5,
        "it starts from where it was"
    );
    assert!(top(&screen, 1) < 1.5);
    screen.advance(60.0);
    let halfway = top(&screen, 3);
    assert!(halfway > 1.0 && halfway < 59.0, "{halfway}");
    let inside = screen.bounds(solstice_ui::testing::key("inside").within(key(("row", 3))));
    assert!(
        (inside.y - halfway - 10.0).abs() < 0.6,
        "the content follows"
    );
    screen.settle();
    for (rank, id) in [3, 1, 2].into_iter().enumerate() {
        assert!((top(&screen, id) - 30.0 * rank as f32).abs() < 0.01);
    }
}

#[test]
fn a_row_removed_lets_the_next_ones_glide_up() {
    let mut screen = screen(&[1, 2, 3]);
    screen.set(|list| list.rows = vec![1, 3]);
    assert!((top(&screen, 3) - 60.0).abs() < 1.5);
    assert!(top(&screen, 1).abs() < 0.01, "the first one does not move");
    screen.settle();
    assert!((top(&screen, 3) - 30.0).abs() < 0.01);
}

#[test]
fn a_change_that_is_not_about_siblings_moves_everything_at_once() {
    let mut screen = screen(&[1, 2]);
    screen.set(|list| list.padding = 40.0);
    assert!((top(&screen, 1) - 40.0).abs() < 0.01);
    assert!(screen.is_idle());
}

#[test]
fn a_new_order_on_the_way_does_not_make_a_jump() {
    let mut screen = screen(&[1, 2, 3]);
    screen.set(|list| list.rows = vec![3, 1, 2]);
    screen.advance(60.0);
    let before = top(&screen, 3);
    screen.set(|list| list.rows = vec![1, 2, 3]);
    assert!((top(&screen, 3) - before).abs() < 1.5);
    screen.settle();
    assert!((top(&screen, 3) - 60.0).abs() < 0.01);
}

#[test]
fn less_motion_puts_everything_in_place_at_once() {
    let mut screen = screen(&[1, 2, 3]);
    screen.ui().set_reduced_motion(true);
    screen.set(|list| list.rows = vec![3, 1, 2]);
    assert!(top(&screen, 3).abs() < 0.01);
    assert!(screen.is_idle());
}

#[test]
fn tiles_that_shrink_change_size_smoothly() {
    let mut screen = Harness::<_, ()>::new(2_u64, |count: &u64| {
        let tiles = (0..*count).map(|id| {
            row()
                .key(("tile", id))
                .height(40.0)
                .fill_space()
                .glide(motion::ROWS)
        });
        row().children(tiles)
    });
    screen.set(|count| *count = 4);
    let width = screen.bounds(key(("tile", 0))).width;
    assert!(width > 390.0, "{width}");
    screen.settle();
    assert!((screen.bounds(key(("tile", 0))).width - 200.0).abs() < 0.01);
}

#[test]
fn a_page_leaves_no_band_empty_in_a_frame_that_shrinks() {
    let page = |id: u64| {
        column()
            .key(("frame", id))
            .height(40.0)
            .fill_space()
            .glide(motion::SIDEBAR)
            .child(page_surface(id).key(("page", id)).full())
    };
    let mut screen = Harness::<_, ()>::new(1_u64, move |count: &u64| {
        row().children((0..*count).map(page))
    });
    screen.set(|count| *count = 2);
    for _ in 0..12 {
        let frame = screen.bounds(key(("frame", 0)));
        let page = screen.bounds(key(("page", 0)));
        assert!((frame.width - page.width).abs() < 1.0, "{frame:?} {page:?}");
        screen.advance(16.0);
    }
    screen.settle();
    assert!((screen.bounds(key(("page", 0))).width - 400.0).abs() < 0.01);

    screen.set(|count| *count = 1);
    let page = screen.bounds(key(("page", 0)));
    assert!(
        (page.width - 800.0).abs() < 0.01,
        "it grows at once: {page:?}"
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn whatever_the_changes_rows_end_at_their_place(
        orders in prop::collection::vec(
            prop::sample::subsequence((0_u64..8).collect::<Vec<_>>(), 1..8).prop_shuffle(), 1..5),
        pause in 1.0_f64..120.0,
    ) {
        let mut screen = screen(&[0, 1, 2]);
        let last = orders.last().unwrap().clone();
        for rows in orders {
            screen.set(|list| list.rows = rows);
            screen.advance(pause);
        }
        screen.settle();
        for (position, id) in last.iter().enumerate() {
            prop_assert!((top(&screen, *id) - 30.0 * position as f32).abs() < 0.01);
        }
    }
}
