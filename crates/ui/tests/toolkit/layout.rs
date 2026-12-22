use crate::support::{assert_rect, swatch};
use proptest::prelude::*;
use solstice_ui::prelude::*;
use solstice_ui::testing::{Harness, key};

fn screen(view: impl Fn() -> Element<()> + 'static) -> Harness<(), ()> {
    Harness::of(view).size(400.0, 300.0)
}

fn cell(name: &'static str, width: f32, height: f32) -> Element<()> {
    row().key(name).size(width, height)
}

#[test]
fn the_view_fills_the_window() {
    let screen = screen(|| row().key("view"));
    assert_rect(screen.bounds(key("view")), 0.0, 0.0, 400.0, 300.0);
}

#[test]
fn a_view_with_a_height_keeps_it() {
    let screen = screen(|| row().key("view").height(50.0));
    assert_rect(screen.bounds(key("view")), 0.0, 0.0, 400.0, 50.0);
}

#[test]
fn a_row_puts_children_side_by_side_and_centres_them() {
    let screen = screen(|| {
        row()
            .height(100.0)
            .gap(10.0)
            .padding(5.0)
            .child(cell("a", 40.0, 20.0))
            .child(cell("b", 60.0, 90.0))
    });
    assert_rect(screen.bounds(key("a")), 5.0, 40.0, 40.0, 20.0);
    assert_rect(screen.bounds(key("b")), 55.0, 5.0, 60.0, 90.0);
}

#[test]
fn a_column_stacks_children_and_stretches_them() {
    let screen = screen(|| {
        column()
            .gap(4.0)
            .child(row().key("a").height(20.0))
            .child(row().key("b").height(30.0).margin_x(10.0))
    });
    assert_rect(screen.bounds(key("a")), 0.0, 0.0, 400.0, 20.0);
    assert_rect(screen.bounds(key("b")), 10.0, 24.0, 380.0, 30.0);
}

#[test]
fn free_space_goes_to_those_who_ask() {
    let screen = screen(|| {
        row()
            .child(cell("fixed", 100.0, 10.0))
            .child(row().key("one").height(10.0).grow(1.0))
            .child(row().key("two").height(10.0).grow(2.0))
    });
    assert_rect(screen.bounds(key("one")), 100.0, 145.0, 100.0, 10.0);
    assert_rect(screen.bounds(key("two")), 200.0, 145.0, 200.0, 10.0);
}

#[test]
fn missing_space_is_taken_from_those_who_accept() {
    let screen = screen(|| {
        row()
            .child(cell("rigid", 300.0, 10.0).shrink(0.0))
            .child(cell("supple", 300.0, 10.0))
    });
    assert_rect(screen.bounds(key("rigid")), 0.0, 145.0, 300.0, 10.0);
    assert_rect(screen.bounds(key("supple")), 300.0, 145.0, 100.0, 10.0);
}

#[test]
fn a_wrapping_row_continues_on_the_next_line() {
    let screen = screen(|| {
        row()
            .width(100.0)
            .wrap()
            .gap(10.0)
            .children(["a", "b", "c"].map(|name| cell(name, 45.0, 20.0)))
    });
    assert_rect(screen.bounds(key("b")), 55.0, 0.0, 45.0, 20.0);
    assert_rect(screen.bounds(key("c")), 0.0, 30.0, 45.0, 20.0);
}

#[test]
fn percentages_refer_to_the_parent() {
    let screen = screen(|| {
        column().child(
            row()
                .key("half")
                .size(percent(50.0), percent(25.0))
                .min_width(10.0)
                .max_height(60.0),
        )
    });
    assert_rect(screen.bounds(key("half")), 0.0, 0.0, 200.0, 60.0);
}

#[test]
fn an_absolute_child_is_placed_by_its_insets_without_moving_others() {
    let screen = screen(|| {
        column()
            .child(
                row()
                    .key("badge")
                    .absolute()
                    .right(10.0)
                    .bottom(20.0)
                    .square(16.0),
            )
            .child(cell("content", 40.0, 40.0))
            .child(row().key("cover").inset(5.0))
    });
    assert_rect(screen.bounds(key("badge")), 374.0, 264.0, 16.0, 16.0);
    assert_rect(screen.bounds(key("content")), 0.0, 0.0, 40.0, 40.0);
    assert_rect(screen.bounds(key("cover")), 5.0, 5.0, 390.0, 290.0);
}

#[test]
fn automatic_margins_push_and_centre() {
    let screen = screen(|| {
        column()
            .child(cell("centred", 100.0, 10.0).margin_x(Length::Auto))
            .child(cell("pushed", 100.0, 10.0).margin_left(Length::Auto))
    });
    assert_rect(screen.bounds(key("centred")), 150.0, 0.0, 100.0, 10.0);
    assert_rect(screen.bounds(key("pushed")), 300.0, 10.0, 100.0, 10.0);
}

#[test]
fn an_aspect_ratio_gives_the_missing_side() {
    let screen = screen(|| column().child(row().key("tile").width(160.0).aspect_ratio(16.0 / 9.0)));
    assert_rect(screen.bounds(key("tile")), 0.0, 0.0, 160.0, 90.0);
}

#[test]
fn letters_of_different_sizes_can_share_a_baseline() {
    let mut screen = screen(|| {
        row()
            .align(Align::Baseline)
            .child(text("Big").font(30.0, 40.0).key("big"))
            .child(text("small").font(10.0, 14.0).key("small"))
    });
    let (big, small) = (screen.bounds(key("big")), screen.bounds(key("small")));
    assert!(
        small.y > big.y + 10.0,
        "{small:?} hangs from the top of {big:?}"
    );
    assert!(small.bottom() < big.bottom());
    screen.refresh();
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    #[test]
    fn edges_are_on_the_pixel_grid_and_neighbours_touch(
        scale in prop::sample::select(vec![1.0_f32, 1.25, 1.5, 1.75, 2.0]),
        widths in prop::collection::vec(1.0_f32..60.0, 2..6),
        padding in 0.0_f32..9.0,
    ) {
        let count = widths.len();
        let view = move || {
            let cells = widths.iter().zip(0_u64..).map(|(width, id)| {
                swatch(Color::BLACK).key(("cell", id)).size(*width, 10.3).shrink(0.0)
            });
            row::<()>().padding(padding).children(cells)
        };
        let screen = Harness::of(view).scale(scale);
        let mut right: Option<f32> = None;
        for id in 0..count as u64 {
            let bounds = screen.bounds(key(("cell", id)));
            for edge in [bounds.x, bounds.y, bounds.right(), bounds.bottom()] {
                let physical = edge * scale;
                prop_assert!((physical - physical.round()).abs() < 0.01, "{physical}");
            }
            if let Some(right) = right {
                prop_assert!((bounds.x - right).abs() < 0.001);
            }
            right = Some(bounds.right());
        }
    }
}
