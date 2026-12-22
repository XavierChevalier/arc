use crate::support::{RED, quad_filled, runs};
use proptest::prelude::*;
use solstice_ui::prelude::*;
use solstice_ui::testing::{Harness, key};
use std::iter::once;

const LOREM: &str = "A quick brown fox jumps over the lazy dog, then has a nap in the sun";

fn width_of(view: impl Fn() -> Element<()> + 'static) -> f32 {
    let screen = Harness::of(move || row().child(view().key("text")));
    screen.bounds(key("text")).width
}

fn glyphs(screen: &Harness<(), ()>) -> usize {
    runs(screen.scene())
        .iter()
        .map(|run| run.glyphs.len())
        .sum()
}

fn rows_of_glyphs(screen: &Harness<(), ()>) -> usize {
    let mut rows: Vec<i32> = Vec::new();
    for run in runs(screen.scene()) {
        rows.extend(run.glyphs.iter().map(|glyph| glyph.y));
    }
    rows.sort_unstable();
    rows.dedup();
    rows.len()
}

#[test]
fn a_text_is_as_wide_as_its_letters_and_as_high_as_its_line() {
    let screen =
        Harness::<_, ()>::of(|| row().child(text("Settings").key("text").font(13.0, 18.0)));
    let bounds = screen.bounds(key("text"));
    assert!((40.0..60.0).contains(&bounds.width), "{bounds:?}");
    assert!((bounds.height - 18.0).abs() < 0.01);
}

#[test]
fn heavier_letters_are_wider() {
    let regular = width_of(|| text("Heavier"));
    let bold = width_of(|| text("Heavier").weight(weight::BOLD));
    assert!(bold > regular, "{bold} <= {regular}");
}

#[test]
fn fixed_width_letters_all_have_the_same_width() {
    let narrow = width_of(|| text("iiii").mono());
    let wide = width_of(|| text("mmmm").mono().weight(weight::BOLD));
    assert!((narrow - wide).abs() < 0.01);
}

#[test]
fn typography_is_inherited() {
    let own = width_of(|| text("Inherited").font(20.0, 28.0));
    let inherited = Harness::<_, ()>::of(|| {
        row()
            .font(20.0, 28.0)
            .child(column().child(text("Inherited").key("text").align_self(Align::Start)))
    });
    assert!((inherited.bounds(key("text")).width - own).abs() < 0.01);
}

#[test]
fn a_long_text_wraps_in_its_box() {
    let screen = Harness::<_, ()>::of(|| {
        column().child(text(LOREM).key("text").width(120.0).font(13.0, 18.0))
    });
    let bounds = screen.bounds(key("text"));
    assert!(bounds.height > 18.0 * 3.0, "{bounds:?}");
    let lines = (bounds.height / 18.0).round() as usize;
    assert_eq!(rows_of_glyphs(&screen), lines);
}

#[test]
fn line_breaks_start_a_new_line() {
    let screen = Harness::<_, ()>::of(|| column().child(text("one\ntwo\n\nfour").key("text")));
    assert!((screen.bounds(key("text")).height - 18.0 * 4.0).abs() < 0.01);
}

/// Titles and messages are written by pages, which may use any letter. The layout library panics
/// when a paragraph ends inside of what it takes for a line, with another direction behind.
#[test]
fn no_separator_breaks_the_layout_or_adds_a_line() {
    let separators = [
        '\n', '\r', '\u{1c}', '\u{1d}', '\u{1e}', '\u{85}', '\u{2028}', '\u{2029}',
    ];
    let texts = separators.into_iter().flat_map(|separator| {
        [
            "\u{5d0}|",
            "a|\u{5d0}",
            "\u{5d0}|a",
            "|\u{5d0}",
            "|a||\u{5d0}b",
        ]
        .map(|pattern| pattern.replace('|', &separator.to_string()))
    });
    for content in texts {
        for (lines, highlighted) in [(0, false), (0, true), (1, false), (1, true)] {
            let strong = Highlight {
                weight: Some(700),
                ..Highlight::default()
            };
            let words = content.clone();
            let screen = Harness::of(move || {
                let label = text(words.clone()).key("text").width(60.0);
                let label = label.when(lines > 0, |label| label.max_lines(lines));
                let label = label.when(highlighted, |label| label.highlight(once(0..1), strong));
                column::<()>().child(label)
            });
            let height = screen.bounds(key("text")).height;
            assert!(lines == 0 || height <= 18.01, "{content:?}: {height}");
        }
    }
}

#[test]
fn a_truncated_text_stays_on_one_line_and_loses_letters() {
    let view = |width: f32| move || column().child(text(LOREM).key("text").truncate().width(width));
    let (short, long) = (
        Harness::<_, ()>::of(view(100.0)),
        Harness::<_, ()>::of(view(800.0)),
    );
    assert!((short.bounds(key("text")).height - 18.0).abs() < 0.01);
    assert!(glyphs(&short) < glyphs(&long) / 2);
    let run = runs(short.scene())[0].clone();
    assert!(run.glyphs.iter().all(|glyph| glyph.x <= 100));
}

#[test]
fn a_truncated_text_gives_way_to_its_neighbours() {
    let screen = Harness::<_, ()>::of(|| {
        row()
            .width(200.0)
            .child(text(LOREM).truncate().key("title"))
            .child(icon("close").key("close"))
    });
    assert!((screen.bounds(key("title")).width - 180.0).abs() < 0.01);
    assert!((screen.bounds(key("close")).x - 180.0).abs() < 0.01);
}

#[test]
fn the_middle_of_an_address_can_be_left_out() {
    let address = "https://example.com/a/very/long/path/to/some/document.html";
    let view = move |middle: bool| {
        move || {
            let text = text(address).width(150.0);
            let text = if middle {
                text.truncate_middle()
            } else {
                text.truncate()
            };
            column().child(text)
        }
    };
    let last_glyph = |middle: bool| {
        let screen = Harness::<_, ()>::of(view(middle));
        runs(screen.scene())[0].glyphs.last().unwrap().key.glyph_id
    };
    let whole = Harness::<_, ()>::of(move || column().child(text(address)));
    let end = runs(whole.scene())[0].glyphs.last().unwrap().key.glyph_id;
    assert_eq!(last_glyph(true), end);
    assert_ne!(last_glyph(false), end);
}

#[test]
fn the_start_of_a_name_can_be_left_out() {
    let glyphs_of = |name: &'static str| {
        let screen =
            Harness::<_, ()>::of(move || column().child(text(name).truncate_start().width(150.0)));
        let shown = &runs(screen.scene())[0].glyphs;
        assert!(shown.iter().all(|glyph| (0..=150).contains(&glyph.x)));
        let glyphs = shown.iter().map(|glyph| glyph.key.glyph_id);
        glyphs.collect::<Vec<_>>()
    };
    let shown = glyphs_of("accounts.bank.example.session-0123456789.elsewhere.example");
    let other = glyphs_of("harmless.shop.example.session-0123456789.elsewhere.example");
    assert_eq!(shown, other, "the start is out of sight");
    assert!(shown.ends_with(&glyphs_of("elsewhere.example")));
}

/// Pages write addresses of millions of letters.
#[test]
fn a_text_costs_what_shows_of_it_and_not_what_it_hides() {
    let endless = |start: &str, end: &str| format!("{start}{}{end}", "a%20é".repeat(100_000));
    let cuts: [fn(Element<()>) -> Element<()>; 4] = [
        Element::truncate,
        Element::truncate_middle,
        Element::truncate_start,
        |text| text.max_lines(2),
    ];
    let shown = |cut: fn(Element<()>) -> Element<()>, name: String| {
        let view = move || column().child(cut(text(name.clone())).width(150.0));
        let screen = Harness::<_, ()>::of(view);
        assert!(screen.stats().shaped_bytes < 20_000);
        let runs = runs(screen.scene());
        let glyphs = runs.iter().flat_map(|run| run.glyphs.iter());
        glyphs.map(|glyph| glyph.key.glyph_id).collect::<Vec<_>>()
    };
    for (index, cut) in cuts.into_iter().enumerate() {
        let whole = shown(cut, endless("Seen", "seen"));
        let (start, end) = (index != 2, index == 1 || index == 2);
        assert_eq!(whole != shown(cut, endless("Here", "seen")), start);
        assert_eq!(whole != shown(cut, endless("Seen", "here")), end);
    }
}

/// The part that is left out does not move the colours of the rest.
#[test]
fn the_end_of_an_endless_name_keeps_its_colour() {
    let screen = Harness::<_, ()>::of(|| {
        let name = format!("{}end", "a".repeat(500_000));
        let strong = Highlight {
            color: Some(RED),
            ..Highlight::default()
        };
        let name = text(name).highlight(once(500_000..500_003), strong);
        column().child(name.truncate_middle().width(150.0))
    });
    let runs = runs(screen.scene());
    let strong = runs.iter().filter(|run| run.color == RED);
    let glyphs: usize = strong.map(|run| run.glyphs.len()).sum();
    assert_eq!(glyphs, 3);
}

#[test]
fn the_number_of_lines_can_be_limited() {
    let screen =
        Harness::<_, ()>::of(|| column().child(text(LOREM).key("text").max_lines(2).width(120.0)));
    assert!((screen.bounds(key("text")).height - 36.0).abs() < 0.01);
    assert_eq!(rows_of_glyphs(&screen), 2);
}

#[test]
fn text_can_be_aligned() {
    let first_glyph = |align: TextAlign| {
        let screen = Harness::<_, ()>::of(move || {
            column().child(text("Centre").width(200.0).text_align(align))
        });
        runs(screen.scene())[0].glyphs[0].x
    };
    let (start, center, end) = (
        first_glyph(TextAlign::Start),
        first_glyph(TextAlign::Center),
        first_glyph(TextAlign::End),
    );
    assert!(
        start < 3 && start < center && center < end,
        "{start} {center} {end}"
    );
    let screen_width = 200 - end;
    assert!(
        (center - end / 2).abs() <= 2,
        "{center} is not halfway to {screen_width}"
    );
}

#[test]
fn highlighted_letters_have_their_own_colour_and_background() {
    let marked = Highlight {
        color: Some(RED),
        background: Some(Color::hex(0x00ff_ffaa)),
        ..Highlight::default()
    };
    let screen = Harness::<_, ()>::of(move || {
        column().child(text("mark the word here").highlight(std::iter::once(9..13), marked))
    });
    let runs = runs(screen.scene());
    let lengths: Vec<usize> = runs.iter().map(|run| run.glyphs.len()).collect();
    assert_eq!(lengths, [9, 4, 5]);
    assert_eq!(runs[1].color, RED);
    let background = quad_filled(screen.scene(), Color::hex(0x00ff_ffaa)).unwrap();
    let first = runs[1].glyphs[0].x as f32;
    assert!(
        (background.rect.x - first).abs() < 2.0,
        "{background:?} {first}"
    );
}

#[test]
fn a_heavier_highlight_takes_more_room() {
    let strong = Highlight {
        weight: Some(weight::BOLD),
        ..Highlight::default()
    };
    let plain = width_of(|| text("matching words"));
    let marked = width_of(move || text("matching words").highlight(std::iter::once(0..8), strong));
    assert!(marked > plain);
}

#[test]
fn colour_does_not_change_the_shape_of_a_text() {
    let mut screen = Harness::new(Color::BLACK, |color: &Color| {
        column::<()>().child(text("same letters").color(*color))
    });
    screen.set(|color| *color = RED);
    assert_eq!(screen.stats().shaped, 0);
    assert_eq!(screen.stats().measured, 0);
    assert_eq!(runs(screen.scene())[0].color, RED);
}

#[test]
fn a_text_is_measured_again_when_its_typography_changes() {
    let mut screen = Harness::new(13.0, |size: &f32| {
        row::<()>()
            .font(*size, size * 1.5)
            .child(text("Inherited size").key("text"))
    });
    let before = screen.bounds(key("text")).width;
    screen.set(|size| *size = 26.0);
    let after = screen.bounds(key("text")).width;
    assert!((after - before * 2.0).abs() < 2.0, "{before} then {after}");
}

#[test]
fn text_is_sharp_at_any_scale() {
    let view = || column::<()>().child(text("Scale").font(13.0, 18.0));
    let (one, two) = (Harness::of(view), Harness::of(view).scale(2.0));
    let (small, large) = (runs(one.scene())[0], runs(two.scene())[0]);
    let size = |bits: u32| f32::from_bits(bits);
    assert!((size(small.glyphs[0].key.font_size_bits) - 13.0).abs() < 0.01);
    assert!((size(large.glyphs[0].key.font_size_bits) - 26.0).abs() < 0.01);
    assert!((large.glyphs[4].x - small.glyphs[4].x * 2).abs() <= 2);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn any_text_with_any_highlight_can_be_shown(
        content in "\\PC{0,24}",
        ranges in prop::collection::vec((0_usize..80, 0_usize..80), 0..4),
        width in 0.0_f32..200.0,
        lines in 0_u16..4,
    ) {
        let strong = Highlight {
            color: Some(RED),
            weight: Some(700),
            background: Some(RED),
        };
        let view = move || {
            let ranges = ranges.iter().map(|(start, end)| *start..*end);
            let text = text(content.clone()).key("text").width(width).highlight(ranges, strong);
            let text = text.when(lines > 0, |text| text.max_lines(lines));
            column::<()>().child(text)
        };
        let screen = Harness::of(view);
        let height = screen.bounds(key("text")).height;
        prop_assert!(lines == 0 || height <= 18.0 * f32::from(lines) + 0.01, "{height}");
    }
}
