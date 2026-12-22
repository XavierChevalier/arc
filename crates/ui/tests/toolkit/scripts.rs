//! Texts in every script, and what pages may put in a title: nothing of it stops the program.

use crate::fields::{Screen, caret, line};
use proptest::prelude::*;
use solstice_ui::prelude::*;
use solstice_ui::testing::Harness;

/// Letters that go left, letters that go right, letters made of several, and signs that change
/// how others are written.
const PIECES: [&str; 48] = [
    "a",
    "word",
    " ",
    "  ",
    ".",
    "/",
    "-",
    "(",
    ")",
    "12",
    "é",
    "e\u{301}",
    "\u{301}",
    "ß",
    "ﬁ",
    "שלום",
    "א",
    "עִבְרִית",
    "مرحبا",
    "م",
    "لا",
    "\u{640}",
    "٣٤",
    "نَصّ",
    "नमस्ते",
    "क्ष",
    "ि",
    "日本語",
    "漢",
    "かな",
    "한국어",
    "\u{1112}\u{1161}\u{11ab}",
    "ไทย",
    "🌻",
    "👩‍👩‍👧‍👦",
    "🏳️‍🌈",
    "🇫🇷",
    "🇫",
    "👍🏽",
    "\u{200d}",
    "\u{200b}",
    "\u{200e}",
    "\u{200f}",
    "\u{202e}",
    "\u{202c}",
    "\u{2066}",
    "\u{2069}",
    "\u{fe0f}",
];
const CONTROLS: [&str; 16] = [
    "\n", "\r", "\r\n", "\t", "\u{0}", "\u{1}", "\u{b}", "\u{c}", "\u{1c}", "\u{1d}", "\u{1e}",
    "\u{1f}", "\u{85}", "\u{2028}", "\u{2029}", "\u{feff}",
];

fn written() -> impl Strategy<Value = String> {
    let pieces = PIECES.into_iter().chain(CONTROLS).collect::<Vec<_>>();
    let piece = prop_oneof![
        12 => prop::sample::select(pieces).prop_map(str::to_owned),
        1 => any::<char>().prop_map(String::from),
    ];
    prop::collection::vec(piece, 0..14).prop_map(|pieces| pieces.concat())
}

/// What a user does in a field.
#[derive(Clone, Debug)]
enum Act {
    Type(String),
    Compose(String),
    Commit(String),
    Press(solstice_ui::input::Chord),
    Click(f32),
}

fn act() -> impl Strategy<Value = Act> {
    let held = prop::sample::select(vec![
        Modifiers::NONE,
        Modifiers::SHIFT,
        Modifiers::CONTROL,
        Modifiers {
            shift: true,
            ..Modifiers::CONTROL
        },
    ]);
    let keys = prop::sample::select(vec![
        Key::ArrowLeft,
        Key::ArrowRight,
        Key::ArrowUp,
        Key::ArrowDown,
        Key::Home,
        Key::End,
        Key::Backspace,
        Key::Delete,
        Key::from('a'),
        Key::from('z'),
        Key::from('x'),
        Key::from('v'),
    ]);
    prop_oneof![
        3 => written().prop_map(Act::Type),
        1 => written().prop_map(Act::Compose),
        1 => written().prop_map(Act::Commit),
        8 => (held, keys).prop_map(|(held, key)| Act::Press((held, key).into())),
        2 => (0.0_f32..200.0).prop_map(Act::Click),
    ]
}

fn perform(screen: &mut Screen, act: Act) {
    match act {
        Act::Type(text) => screen.type_text(&text),
        Act::Compose(text) => screen.compose(&text),
        Act::Commit(text) => screen.commit(&text),
        Act::Press(chord) => {
            screen.press_key(chord);
        }
        Act::Click(x) => screen.click_at(x, 8.0),
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]

    #[test]
    fn any_text_can_be_shown(written in written(), width in 1.0_f32..200.0) {
        Harness::<_, ()>::of(move || {
            let lines = [
                text(written.clone()),
                text(written.clone()).max_lines(1),
                text(written.clone()).max_lines(2),
                text(written.clone()).truncate_middle(),
                text(written.clone()).single_line(),
            ];
            column().width(width).children(lines)
        });
    }

    #[test]
    fn any_text_can_be_edited(value in written(), acts in prop::collection::vec(act(), 0..12)) {
        let mut screen = line(&value);
        for act in acts {
            perform(&mut screen, act);
        }
        prop_assert!(caret(&screen).is_some(), "the caret is always somewhere");
    }

    /// Whichever way a text is written, the arrows go through it and come back.
    #[test]
    fn the_arrows_go_from_one_end_of_a_text_to_the_other(value in written()) {
        let mut screen = line(&value);
        let far = value.chars().count() + 1;
        for (end, back) in [(Key::Home, Key::End), (Key::End, Key::Home)] {
            screen.press_key(end.clone());
            let start = caret(&screen);
            screen.press_key(back.clone());
            let other = caret(&screen);
            let mut arrived = [false; 2];
            for (arrived, arrow) in arrived.iter_mut().zip([Key::ArrowLeft, Key::ArrowRight]) {
                screen.press_key(back.clone());
                for _ in 0..far {
                    screen.press_key(arrow.clone());
                }
                *arrived = caret(&screen) == start || start == other;
            }
            prop_assert!(arrived[0] || arrived[1], "{start:?} is never reached");
        }
    }
}
