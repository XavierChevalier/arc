//! Text reduced to what matters when searching: no case, no accents.

use std::ops::Range;

/// One letter of a folded text, and the bytes of the original it comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Letter {
    pub(super) c: char,
    start: u32,
    end: u32,
    /// A word starts here: after a space or a sign, or at a capital inside a name.
    pub(super) starts_word: bool,
}

impl Letter {
    pub(super) fn range(self) -> Range<usize> {
        self.start as usize..self.end as usize
    }
}

pub(super) fn folded(text: &str) -> impl Iterator<Item = Letter> + '_ {
    let mut previous = ' ';
    text.char_indices().flat_map(move |(start, c)| {
        let starts_word = c.is_alphanumeric()
            && (!previous.is_alphanumeric() || (previous.is_lowercase() && c.is_uppercase()));
        if !is_mark(c) {
            previous = c;
        }
        let (letters, count) = plain(c);
        letters
            .into_iter()
            .take(count)
            .enumerate()
            .map(move |(index, letter)| Letter {
                c: letter,
                start: start as u32,
                end: (start + c.len_utf8()) as u32,
                starts_word: starts_word && index == 0,
            })
    })
}

/// The letters of [`folded`] alone, when their place does not matter.
pub(super) fn folded_letters(text: &str) -> impl Iterator<Item = char> + '_ {
    text.chars().flat_map(|c| {
        let (letters, count) = plain(c);
        letters.into_iter().take(count)
    })
}

/// Replaces the content of `letters` with the first ones of `text`.
pub(super) fn fold_into(letters: &mut Vec<Letter>, text: &str, limit: usize) {
    letters.clear();
    if !text.is_ascii() {
        letters.extend(folded(text).take(limit));
        return;
    }
    // Same result, several times faster, for most texts.
    let mut previous = b' ';
    letters.extend((0_u32..).zip(text.bytes().take(limit)).map(|(start, b)| {
        let starts_word = b.is_ascii_alphanumeric()
            && (!previous.is_ascii_alphanumeric()
                || (previous.is_ascii_lowercase() && b.is_ascii_uppercase()));
        previous = b;
        Letter {
            c: char::from(b.to_ascii_lowercase()),
            start,
            end: start + 1,
            starts_word,
        }
    }));
}

/// Accents written as separate characters, the way macOS stores file names.
fn is_mark(c: char) -> bool {
    ('\u{300}'..='\u{36f}').contains(&c)
}

/// The one to three letters that stand for `c`; none for a lone accent.
fn plain(c: char) -> ([char; 3], usize) {
    if c.is_ascii() {
        return ([c.to_ascii_lowercase(); 3], 1);
    }
    let mut letters = [' '; 3];
    let mut count = 0;
    let mut push = |letter| {
        if let Some(place) = letters.get_mut(count) {
            *place = letter;
            count += 1;
        }
    };
    for lower in c.to_lowercase().filter(|c| !is_mark(*c)) {
        match unaccented(lower) {
            Some(plain) => plain.chars().for_each(&mut push),
            None => push(lower),
        }
    }
    (letters, count)
}

/// The plain spelling of letters that people type without their accent.
fn unaccented(c: char) -> Option<&'static str> {
    Some(match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' | 'ǎ' | 'ạ' | 'ả' | 'ấ' | 'ầ' | 'ẩ'
        | 'ẫ' | 'ậ' | 'ắ' | 'ằ' | 'ẳ' | 'ẵ' | 'ặ' => "a",
        'æ' => "ae",
        'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => "c",
        'ď' | 'đ' | 'ð' => "d",
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' | 'ẹ' | 'ẻ' | 'ẽ' | 'ế' | 'ề' | 'ể'
        | 'ễ' | 'ệ' => "e",
        'ĝ' | 'ğ' | 'ġ' | 'ģ' => "g",
        'ĥ' | 'ħ' => "h",
        'ì' | 'í' | 'î' | 'ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' | 'ỉ' | 'ị' => "i",
        'ĵ' => "j",
        'ķ' => "k",
        'ĺ' | 'ļ' | 'ľ' | 'ŀ' | 'ł' => "l",
        'ñ' | 'ń' | 'ņ' | 'ň' => "n",
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ŏ' | 'ő' | 'ơ' | 'ọ' | 'ỏ' | 'ố' | 'ồ' | 'ổ'
        | 'ỗ' | 'ộ' | 'ớ' | 'ờ' | 'ở' | 'ỡ' | 'ợ' => "o",
        'œ' => "oe",
        'ŕ' | 'ŗ' | 'ř' => "r",
        'ś' | 'ŝ' | 'ş' | 'š' | 'ș' => "s",
        'ß' => "ss",
        'ţ' | 'ť' | 'ŧ' | 'ț' => "t",
        'þ' => "th",
        'ù' | 'ú' | 'û' | 'ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' | 'ư' | 'ụ' | 'ủ' | 'ứ' | 'ừ'
        | 'ử' | 'ữ' | 'ự' => "u",
        'ŵ' => "w",
        'ý' | 'ÿ' | 'ŷ' | 'ỳ' | 'ỵ' | 'ỷ' | 'ỹ' => "y",
        'ź' | 'ż' | 'ž' => "z",
        'ά' => "α",
        'έ' => "ε",
        'ή' => "η",
        'ί' | 'ϊ' | 'ΐ' => "ι",
        'ό' => "ο",
        'ύ' | 'ϋ' | 'ΰ' => "υ",
        'ώ' => "ω",
        'ς' => "σ",
        'ё' => "е",
        '’' | '‘' | 'ʼ' => "'",
        '‐' | '‑' | '–' | '—' => "-",
        '\u{a0}' | '\u{202f}' | '\u{2009}' => " ",
        _ => return None,
    })
}

/// Joins sorted ranges that touch or overlap.
pub(super) fn merged(mut ranges: Vec<Range<usize>>) -> Vec<Range<usize>> {
    ranges.sort_by_key(|range| (range.start, range.end));
    let mut joined: Vec<Range<usize>> = Vec::with_capacity(ranges.len());
    for range in ranges {
        match joined.last_mut() {
            Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
            _ => joined.push(range),
        }
    }
    joined
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn fold(text: &str) -> String {
        folded(text).map(|letter| letter.c).collect()
    }

    fn words(text: &str) -> String {
        folded(text)
            .filter(|letter| letter.starts_word)
            .map(|letter| letter.c)
            .collect()
    }

    #[test]
    fn case_and_accents_disappear() {
        assert_eq!(
            fold("Éléphant ÇA Straße Œuvre"),
            "elephant ca strasse oeuvre"
        );
        assert_eq!(fold("e\u{301}te\u{301}"), "ete");
        assert_eq!(fold("Ёлка ΆΛΦΑ İstanbul"), "елка αλφα istanbul");
        assert_eq!(fold("東京"), "東京");
    }

    #[test]
    fn words_start_after_signs_and_at_inner_capitals() {
        assert_eq!(words("GitHub: rust-lang/rust v2"), "ghrlrv");
        assert_eq!(words("HTML éa Éb"), "hee");
    }

    #[test]
    fn letters_know_the_bytes_they_come_from() {
        let text = "aœé";
        let ranges: Vec<_> = folded(text).map(|l| &text[l.range()]).collect();
        assert_eq!(ranges, ["a", "œ", "œ", "é"]);
    }

    proptest! {
        #[test]
        fn the_shortcut_for_plain_texts_changes_nothing(text in "[ -~]{0,30}", limit in 0_usize..40) {
            let mut letters = Vec::new();
            fold_into(&mut letters, &text, limit);
            prop_assert_eq!(letters, folded(&text).take(limit).collect::<Vec<_>>());
        }
    }

    #[test]
    fn touching_ranges_are_joined() {
        assert_eq!(merged(vec![4..5, 0..2, 2..3, 1..2]), [0..3, 4..5]);
    }
}
