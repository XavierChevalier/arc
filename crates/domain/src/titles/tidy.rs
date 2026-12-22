//! Making a page title fit a narrow row.

use super::site_name::{SiteName, fold};
use crate::markup::one_line;
use std::cell::LazyCell;

/// Pieces that say what kind of page this is, not which one.
const BOILERPLATE: [&str; 20] = [
    "home",
    "homepage",
    "home page",
    "index",
    "start",
    "start page",
    "welcome",
    "main page",
    "official site",
    "official website",
    "the official site",
    "the official website",
    "accueil",
    "page d accueil",
    "bienvenue",
    "site officiel",
    "le site officiel",
    "untitled",
    "untitled document",
    "sans titre",
];

/// How many letters the longest of them has.
const LONGEST_BOILERPLATE: usize = 20;

/// Shown when a page has neither a title nor an address.
const NOTHING: &str = "…";

/// A title without what the row already tells: the name of the site, next to its icon;
/// notification counters; and formulas found on every page. Never empty.
///
/// `address` is the address of the page, or its host.
///
/// Runs for every tab at every frame of the sidebar: most titles have nothing to lose, and it must
/// be known quickly.
pub fn tidy_title(title: &str, address: &str) -> String {
    let site = LazyCell::new(|| SiteName::of(address));
    let mut title = visible(title);
    loop {
        let tidied = pass(&title, &site);
        if tidied == title {
            break;
        }
        // Removing a piece can bring another one to the edge. Every pass removes something.
        title = tidied;
    }
    [title, visible(address)]
        .into_iter()
        .find(|text| !text.is_empty())
        .unwrap_or_else(|| NOTHING.into())
}

/// A part of a title, with the separator before it as it was written.
#[derive(Clone, Copy, Debug)]
struct Piece<'a> {
    separator: &'a str,
    text: &'a str,
}

fn pass(title: &str, site: &LazyCell<SiteName, impl FnOnce() -> SiteName>) -> String {
    let mut pieces = split(without_counter(title));
    drop_repetitions(&mut pieces);
    let whole = pieces.clone();
    drop_edges(&mut pieces, |text| site.is_signature(text));
    drop_edges(&mut pieces, is_boilerplate);

    let says_something = match pieces.as_slice() {
        [] => false,
        [only] => !is_boilerplate(only.text),
        _ => true,
    };
    if !says_something {
        // "Home | Example" is the page of Example, not one more home.
        let name = signing_piece(&whole, site).unwrap_or(&site.host);
        if !name.is_empty() {
            return name.to_owned();
        }
    }
    if let Some(first) = pieces.first_mut()
        && let Some((name, rest)) = first.text.split_once(": ")
        && site.is_named_by(name)
    {
        first.text = rest.trim_start();
    }
    join(&pieces)
}

/// How the site calls itself in a title, if it does.
pub(super) fn signature<'a>(title: &'a str, site: &SiteName) -> Option<&'a str> {
    signing_piece(&split(title), site)
}

fn signing_piece<'a>(pieces: &[Piece<'a>], site: &SiteName) -> Option<&'a str> {
    pieces
        .iter()
        .rev()
        .map(|piece| piece.text)
        .find(|text| site.is_named_by(text))
}

/// Text on one line, without the characters that only confuse a narrow row.
fn visible(text: &str) -> String {
    let is_invisible = |c: char| {
        matches!(
            c,
            '\u{ad}' | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}'
                | '\u{2060}'..='\u{2069}' | '\u{feff}'
        )
    };
    let shown: String = text.chars().filter(|c| !is_invisible(*c)).collect();
    one_line(&shown)
}

/// Removes "(3) " or "[99+] " from the start: the row would change with every message.
fn without_counter(title: &str) -> &str {
    let mut title = title;
    while let Some((counter, rest)) = title.split_once(' ')
        && is_counter(counter)
    {
        title = rest;
    }
    if is_counter(title) { "" } else { title }
}

fn is_counter(word: &str) -> bool {
    let inside = [('(', ')'), ('[', ']')]
        .iter()
        .find_map(|(open, close)| word.strip_prefix(*open)?.strip_suffix(*close));
    inside.is_some_and(|inside| {
        let digits = inside.strip_suffix('+').unwrap_or(inside);
        // Four digits are a year.
        (1..=3).contains(&digits.len()) && digits.bytes().all(|byte| byte.is_ascii_digit())
    })
}

/// Cuts a title at its separators, which stand between spaces: "Jean-Paul" is one word.
fn split(title: &str) -> Vec<Piece<'_>> {
    let mut pieces = Vec::new();
    let mut separator = "";
    let mut start = 0;
    let mut position = 0;
    for word in title.split(' ') {
        let end = position + word.len();
        if is_separator(word) {
            pieces.push(Piece {
                separator,
                text: title[start..position].trim(),
            });
            separator = word;
            start = end;
        }
        position = (end + 1).min(title.len());
    }
    pieces.push(Piece {
        separator,
        text: title[start..].trim(),
    });
    pieces.retain(|piece| !piece.text.is_empty());
    pieces
}

fn is_separator(word: &str) -> bool {
    !word.is_empty()
        && word.chars().all(|c| {
            matches!(
                c,
                '-' | '–'
                    | '—'
                    | '|'
                    | '｜'
                    | '·'
                    | '•'
                    | '●'
                    | '∙'
                    | '⋅'
                    | ':'
                    | '/'
                    | '~'
                    | '*'
                    | '«'
                    | '»'
                    | '‹'
                    | '›'
                    | '→'
                    | '←'
                    | '_'
            )
        })
}

fn drop_repetitions(pieces: &mut Vec<Piece<'_>>) {
    if pieces.len() < 2 {
        return;
    }
    let mut seen = Vec::new();
    pieces.retain(|piece| {
        let words = fold(piece.text);
        let repeated = !words.is_empty() && seen.contains(&words);
        seen.push(words);
        !repeated
    });
}

/// Removes the pieces matching `useless` from both ends, but never the last one standing.
fn drop_edges(pieces: &mut Vec<Piece<'_>>, useless: impl Fn(&str) -> bool) {
    while pieces.len() > 1 && pieces.last().is_some_and(|piece| useless(piece.text)) {
        pieces.pop();
    }
    while pieces.len() > 1 && useless(pieces[0].text) {
        pieces.remove(0);
    }
}

fn is_boilerplate(text: &str) -> bool {
    let mut letters = text.chars().filter(|c| c.is_alphanumeric());
    letters.nth(LONGEST_BOILERPLATE).is_none()
        && BOILERPLATE.contains(&fold(text).join(" ").as_str())
}

fn join(pieces: &[Piece<'_>]) -> String {
    let mut title = String::new();
    for piece in pieces {
        if !title.is_empty() {
            title.push(' ');
            title.push_str(piece.separator);
            title.push(' ');
        }
        title.push_str(piece.text);
    }
    title
}

#[cfg(test)]
#[path = "tidy_tests.rs"]
mod tests;
