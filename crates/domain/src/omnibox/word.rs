//! Finding one word of the query in a text.

use super::fold::Letter;
use std::ops::Range;

/// Share of the best possible score under which a word does not match.
const ACCEPTED: f32 = 0.7;

const START_OF_WORD: f32 = 1.0;
const INSIDE_WORD: f32 = 0.25;
const CONSECUTIVE: f32 = 1.0;
const JUMP_TO_WORD: f32 = 0.8;
const JUMP: f32 = 0.3;
const SKIPPED_LETTER: f32 = 0.05;

#[derive(Clone, Debug)]
pub(super) struct FoundWord {
    /// 0 to 1.
    pub(super) score: f32,
    places: Places,
}

/// Indices of the letters of the text.
#[derive(Clone, Debug)]
enum Places {
    Run(Range<usize>),
    Scattered(Vec<usize>),
}

impl FoundWord {
    /// The bytes to highlight, in no particular order.
    pub(super) fn ranges(&self, text: &[Letter]) -> Vec<Range<usize>> {
        match &self.places {
            Places::Run(run) => text[run.clone()].iter().map(|l| l.range()).collect(),
            Places::Scattered(places) => places.iter().map(|p| text[*p].range()).collect(),
        }
    }
}

/// The best way found so far to place the letters of a word up to one of them.
#[derive(Clone, Copy)]
struct Placement {
    score: f32,
    /// Where the previous letter of the word was placed.
    previous: usize,
}

/// The best place for `word` in `text`, if it resembles something there.
pub(super) fn find_word(word: &[char], text: &[Letter]) -> Option<FoundWord> {
    if word.len() > text.len() {
        return None;
    }
    if let Some(start) = start_of_word_with_prefix(word, text) {
        let end = start + word.len() - 1;
        return Some(FoundWord {
            score: score_at(1.0, start, end, text),
            places: Places::Run(start..end + 1),
        });
    }
    let mut rows: Vec<Vec<Option<Placement>>> = Vec::with_capacity(word.len());
    for wanted in word {
        let row = place_letter(*wanted, text, rows.last().map(Vec::as_slice));
        rows.push(row);
    }
    let last = rows.last()?;
    let (end, placement) = last
        .iter()
        .enumerate()
        .filter_map(|(index, placement)| placement.map(|placement| (index, placement)))
        // The first of equal scores: `max_by` would keep the last one.
        .rev()
        .max_by(|(_, a), (_, b)| a.score.total_cmp(&b.score))?;
    let share = placement.score / word.len() as f32;
    if share < ACCEPTED {
        return None;
    }

    let mut positions = vec![end];
    let mut position = end;
    for row in rows.iter().skip(1).rev() {
        position = row[position]?.previous;
        positions.push(position);
    }
    Some(FoundWord {
        score: score_at(share, position, end, text),
        places: Places::Scattered(positions),
    })
}

/// The common case, where nothing can be better: a word of the text starts with the word.
fn start_of_word_with_prefix(word: &[char], text: &[Letter]) -> Option<usize> {
    let starts_here = |start: &usize| {
        let letters = &text[*start..*start + word.len()];
        (letters[0].starts_word || *start == 0)
            && letters
                .iter()
                .zip(word)
                .all(|(letter, wanted)| letter.c == *wanted)
    };
    let starts = 0..=text.len() - word.len();
    starts
        .clone()
        .find(|start| starts_here(start) && ends_word(text, start + word.len() - 1))
        .or_else(|| starts.clone().find(starts_here))
}

fn ends_word(text: &[Letter], end: usize) -> bool {
    text.get(end + 1)
        .is_none_or(|next| next.starts_word || !next.c.is_alphanumeric())
}

/// Among equal matches, a whole word beats a prefix and the start of the text beats the rest.
fn score_at(share: f32, start: usize, end: usize, text: &[Letter]) -> f32 {
    let whole = if ends_word(text, end) { 0.06 } else { 0.0 };
    let first = if start == 0 { 0.04 } else { 0.0 };
    share.mul_add(0.9, whole + first)
}

/// Tries every place for one letter, given the places of the letter before it.
fn place_letter(
    wanted: char,
    text: &[Letter],
    before: Option<&[Option<Placement>]>,
) -> Vec<Option<Placement>> {
    let mut row = vec![None; text.len()];
    // Best placement of the previous letter that leaves a gap, gap cost included.
    let mut distant: Option<Placement> = None;
    for (index, letter) in text.iter().enumerate() {
        let Some(before) = before else {
            if letter.c == wanted {
                let score = if letter.starts_word || index == 0 {
                    START_OF_WORD
                } else {
                    INSIDE_WORD
                };
                row[index] = Some(Placement { score, previous: 0 });
            }
            continue;
        };
        let adjacent = index.checked_sub(1).and_then(|previous| {
            before[previous].map(|placement| Placement {
                score: placement.score + CONSECUTIVE,
                previous,
            })
        });
        if letter.c == wanted {
            let jump = if letter.starts_word {
                JUMP_TO_WORD
            } else {
                JUMP
            };
            let jumped = distant.map(|placement| Placement {
                score: placement.score + jump,
                previous: placement.previous,
            });
            row[index] = better(adjacent, jumped);
        }
        // From the next letter on, the previous one is out of reach without a gap.
        let left_behind = adjacent.map(|placement| Placement {
            score: placement.score - CONSECUTIVE,
            previous: placement.previous,
        });
        distant = better(distant, left_behind).map(|placement| Placement {
            score: placement.score - SKIPPED_LETTER,
            previous: placement.previous,
        });
    }
    row
}

fn better(a: Option<Placement>, b: Option<Placement>) -> Option<Placement> {
    match (a, b) {
        (Some(a), Some(b)) => Some(if b.score > a.score { b } else { a }),
        (one, other) => one.or(other),
    }
}
