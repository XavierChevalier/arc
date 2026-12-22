//! Fuzzy matching of a query against one or several texts.
//!
//! Every word of the query must be found, in any order. A word is found when its letters appear
//! in sequence; letters that follow each other or start a word are worth more, gaps cost, and
//! under a threshold the resemblance is called a coincidence.

use super::fold::{Letter, fold_into, folded_letters, merged};
use super::word::find_word;
use std::ops::Range;

/// The end of longer texts is not searched: it is not shown either.
const MAX_LETTERS: usize = 300;

/// How well a query fits a text.
#[derive(Clone, Debug, PartialEq)]
pub struct TextMatch {
    /// 0 to 1.
    pub score: f32,
    /// Byte ranges of the text to highlight, sorted and disjoint.
    pub ranges: Vec<Range<usize>>,
}

/// Matches `query` against one text; `None` when a word of the query is missing or the query is
/// blank. The same rules as the command bar, for the other lists that can be searched.
pub fn match_text(query: &str, text: &str) -> Option<TextMatch> {
    let mut found = Query::new(query).match_fields(&[(text, 1.0)])?;
    let ranges = found.ranges.pop()?;
    Some(TextMatch {
        score: found.score,
        ranges,
    })
}

#[derive(Clone, Debug)]
pub(super) struct Query {
    words: Vec<Vec<char>>,
}

/// The match of a query spread over several texts.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct FieldsMatch {
    pub(super) score: f32,
    /// For each text, in order.
    pub(super) ranges: Vec<Vec<Range<usize>>>,
}

/// Room for the folded texts, reused from one candidate to the next.
#[derive(Debug, Default)]
pub(super) struct Scratch(Vec<Vec<Letter>>);

impl Query {
    pub(super) fn new(text: &str) -> Self {
        let words = text
            .split_whitespace()
            .map(|word| folded_letters(word).collect())
            .filter(|word: &Vec<char>| !word.is_empty())
            .collect();
        Self { words }
    }

    /// `fields` are texts with their weight, 0 to 1. Each word may be found in another field.
    pub(super) fn match_fields(&self, fields: &[(&str, f32)]) -> Option<FieldsMatch> {
        let mut scratch = Scratch::default();
        let score = self.score_fields(fields, &mut scratch)?;
        let ranges = scratch.0.iter().map(|text| {
            let found = self.words.iter().filter_map(|word| find_word(word, text));
            merged(found.flat_map(|found| found.ranges(text)).collect())
        });
        Some(FieldsMatch {
            score,
            ranges: ranges.collect(),
        })
    }

    /// The score alone, for long lists of which only the best matches are shown.
    pub(super) fn score_fields(
        &self,
        fields: &[(&str, f32)],
        scratch: &mut Scratch,
    ) -> Option<f32> {
        // Most candidates stop here.
        let is_possible = |word: &Vec<char>| fields.iter().any(|(text, _)| contains(text, word));
        if self.words.is_empty() || !self.words.iter().all(is_possible) {
            return None;
        }
        scratch.0.resize_with(fields.len(), Vec::new);
        for (letters, (text, _)) in scratch.0.iter_mut().zip(fields) {
            fold_into(letters, text, MAX_LETTERS);
        }
        let mut total = 0.0;
        let mut length = 0.0;
        for word in &self.words {
            let scores = scratch
                .0
                .iter()
                .zip(fields)
                .filter_map(|(text, (_, weight))| {
                    find_word(word, text).map(|found| found.score * weight)
                });
            total += scores.max_by(f32::total_cmp)? * word.len() as f32;
            length += word.len() as f32;
        }
        Some(total / length)
    }
}

/// Do the letters of the word appear in order, however far apart?
///
/// Runs on the whole history at each keystroke, hence the shortcut for plain English texts.
fn contains(text: &str, word: &[char]) -> bool {
    if text.is_ascii() {
        let mut letters = text.bytes().take(MAX_LETTERS);
        return word
            .iter()
            .all(|wanted| letters.any(|b| char::from(b.to_ascii_lowercase()) == *wanted));
    }
    let mut letters = folded_letters(text).take(MAX_LETTERS);
    word.iter().all(|wanted| letters.any(|c| c == *wanted))
}

#[cfg(test)]
#[path = "matching_tests.rs"]
mod tests;
