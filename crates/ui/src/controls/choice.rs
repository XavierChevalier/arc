use super::Tokens;
use crate::Align;
use crate::element::{ArrowKeys, Element, column, row, text};
use crate::motion;
use crate::scene::Shadow;
use crate::style::{LayoutStyle, PaintStyle, TextStyle, percent};
use accesskit::Role;
use std::borrow::Cow;

type Words = Cow<'static, str>;

const INSET: f32 = 3.0;

/// A few choices side by side, one of which holds. The arrows go from one to the next.
///
/// Nothing is shown as chosen when `chosen` is not the rank of a choice.
pub fn segmented<M, W: Into<Words>>(
    tokens: &Tokens,
    label: impl Into<Words>,
    choices: impl IntoIterator<Item = (W, M)>,
    chosen: usize,
) -> Element<M> {
    let (words, messages): (Vec<Words>, Vec<M>) = choices
        .into_iter()
        .map(|(words, message)| (words.into(), message))
        .unzip();
    let place = |rank| Place {
        rank,
        count: words.len(),
        chosen: (chosen < words.len()).then_some(chosen),
    };
    let segments = messages
        .into_iter()
        .enumerate()
        .map(|(rank, message)| segment(tokens, &words, place(rank)).on_click(message));
    let inside = row()
        .grow(1.0)
        .align(Align::Stretch)
        .when_some(place(0).chosen, |inside, chosen| {
            inside.child(pill(tokens, chosen, words.len()))
        })
        .children(segments);
    row()
        .role(Role::RadioGroup)
        .label(label)
        .arrow_keys(ArrowKeys::HORIZONTAL.choosing())
        .height(tokens.shapes.control_height)
        .align(Align::Stretch)
        .shrink(0.0)
        .padding(INSET)
        .radius(tokens.shapes.control_radius)
        .fill(tokens.colors.surface)
        .typeset(tokens.fonts.body, tokens.colors.text)
        .child(inside)
}

/// Where a segment is, and which one holds.
#[derive(Clone, Copy)]
struct Place {
    rank: usize,
    count: usize,
    chosen: Option<usize>,
}

fn inner_radius(tokens: &Tokens) -> f32 {
    (tokens.shapes.control_radius - INSET).max(0.0)
}

/// What slides under the words, from one choice to the other.
fn pill<M>(tokens: &Tokens, chosen: usize, count: usize) -> Element<M> {
    let share = 100.0 / count as f32;
    let raised = Shadow {
        color: tokens.colors.shadow,
        blur: 3.0,
        spread: 0.0,
        offset: [0.0, 1.0],
    };
    row()
        .key("pill")
        .absolute()
        .top(0.0)
        .bottom(0.0)
        .left(percent(share * chosen as f32))
        .width(percent(share))
        .radius(inner_radius(tokens))
        .fill(tokens.colors.selected)
        .shadow(raised)
        .transition(motion::ROWS)
}

fn segment<M>(tokens: &Tokens, words: &[Words], place: Place) -> Element<M> {
    let colors = tokens.colors;
    let holds = place.chosen == Some(place.rank);
    let color = if holds {
        colors.text
    } else {
        colors.text_muted
    };
    // Tab reaches the group once: on what holds, or else on the first choice.
    let entrance = place.chosen.unwrap_or(0) == place.rank;
    column()
        .key(place.rank as u64)
        .role(Role::RadioButton)
        .checked(holds)
        .position(place.rank + 1, place.count)
        .skip_tab(!entrance)
        .grow(1.0)
        .basis(0.0)
        .centered()
        .padding_x(12.0)
        .radius(inner_radius(tokens))
        .color(color)
        .transition(motion::TOUCH)
        .when_hovered(|s| s.color(colors.text))
        .when_disabled(|s| s.color(colors.text_disabled))
        .focus_ring(tokens)
        .child(word(&words[place.rank]))
        .child(widest(words))
}

fn word<M>(words: &Words) -> Element<M> {
    text(words.clone()).weight(500).single_line()
}

/// Nothing to see, but as wide as the longest words, so that all the segments have one width.
fn widest<M>(words: &[Words]) -> Element<M> {
    column()
        .height(0.0)
        .clip()
        .decorative()
        .children(words.iter().map(word))
}
