//! Lists of thousands of rows, of which only the visible ones are built.

use crate::scrolling::near;
use crate::support::{RED, quads};
use proptest::prelude::*;
use solstice_ui::prelude::*;
use solstice_ui::testing::{Harness, button, key, role};

type Msg = &'static str;

const MANY: usize = 5000;

fn history(selected: Option<usize>) -> Element<Msg> {
    let rows = Rows::uniform(MANY, 25.0)
        .sticky([0, 100, 200])
        .reveal(selected);
    let build = |index: usize| {
        let name = if index.is_multiple_of(100) {
            "Day"
        } else {
            "Visit"
        };
        row()
            .label(format!("{name} {index}"))
            .on_click("visit")
            .fill(RED)
    };
    column().child(
        virtual_list(rows, build)
            .key("history")
            .height(200.0)
            .role(Role::List),
    )
}

#[test]
fn a_long_list_only_builds_what_is_visible() {
    let mut screen = Harness::new(None, |row| history(*row));
    assert!(screen.stats().elements < 40, "{:?}", screen.stats());
    screen.swipe(key("history"), 0.0, -60_000.0);
    assert!(screen.stats().elements < 40);
    let row = screen.find(button("Day 2400"));
    assert!(near(row.bounds.y, 0.0), "{:?}", row.bounds);
    assert!(screen.exists(button("Visit 2407")));
}

#[test]
fn a_long_list_ends_where_it_should() {
    let mut screen = Harness::new(None, |row| history(*row));
    screen.swipe(key("history"), 0.0, -1e9);
    assert!(near(screen.bounds(button("Visit 4999")).bottom(), 200.0));
}

#[test]
fn a_row_far_away_can_be_revealed_by_its_rank() {
    let mut screen = Harness::new(None, |row| history(*row));
    screen.set(|selected| *selected = Some(3000));
    screen.settle();
    assert!(near(screen.bounds(button("Day 3000")).bottom(), 200.0));
    assert!(screen.is_idle());
}

#[test]
fn a_day_header_stays_above_its_rows_even_far_from_it() {
    let mut screen = Harness::new(None, |row| history(*row));
    screen.swipe(key("history"), 0.0, -3750.0);
    assert!(near(screen.bounds(button("Day 100")).y, 0.0));
    screen.set(|selected| *selected = Some(110));
    screen.settle();
    let revealed = screen.bounds(button("Visit 110"));
    assert!(near(revealed.y, 25.0), "below the header: {revealed:?}");
}

#[test]
fn a_list_that_grows_is_filled_again() {
    let mut screen = Harness::<_, Msg>::new(100.0, |height: &f32| {
        let list = virtual_list(Rows::uniform(MANY, 25.0), |_| row().fill(RED));
        column().child(list.height(*height))
    });
    screen.set(|height| *height = 500.0);
    let lowest = quads(screen.scene())
        .iter()
        .map(|quad| quad.rect.bottom())
        .fold(0.0, f32::max);
    assert!(lowest >= 500.0, "{lowest}");
}

#[test]
fn assistive_technologies_know_the_real_length_of_a_list() {
    let mut screen = Harness::new(None, |row| history(*row));
    let tree = screen.ui().accessibility_tree();
    let mut visits = tree
        .nodes
        .iter()
        .filter(|(_, node)| node.label() == Some("Visit 3"));
    let visit = &visits.next().unwrap().1;
    assert_eq!(
        (visit.position_in_set(), visit.size_of_set()),
        (Some(4), Some(MANY))
    );
    assert!(screen.exists(role(Role::List)));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn a_list_is_always_full(
        heights in prop::collection::vec(5.0_f32..60.0, 1..200),
        moves in prop::collection::vec(-900.0_f32..900.0, 1..8),
    ) {
        let total: f32 = heights.iter().sum();
        let mut screen = Harness::<_, Msg>::of(move || {
            let rows = Rows::known(heights.iter().copied());
            column().child(virtual_list(rows, |_| row().fill(RED)).key("list").height(200.0))
        });
        for by in moves {
            screen.swipe(key("list"), 0.0, by);
            let mut covered: Vec<Rect> = quads(screen.scene())
                .into_iter()
                .filter(|quad| quad.rect.width > 10.0)
                .map(|quad| quad.rect)
                .collect();
            covered.sort_by(|a, b| a.y.total_cmp(&b.y));
            prop_assert!(covered[0].y <= 0.5);
            for pair in covered.windows(2) {
                prop_assert!((pair[0].bottom() - pair[1].y).abs() < 0.01);
            }
            prop_assert!(covered.last().unwrap().bottom() >= total.min(200.0) - 1.0);
        }
    }
}
