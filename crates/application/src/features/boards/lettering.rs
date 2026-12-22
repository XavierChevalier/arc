//! The room a text takes on a board.
//!
//! Boards are laid out here, without any font at hand, and must look the same on every computer.
//! So lines are broken here, from the widths of the letters of the font of the interface, and the
//! view draws them as they are given.

use solstice_domain::geometry::Size;

/// Height of a line for a size of one.
pub const LINE_HEIGHT: f32 = 1.35;

/// Widths of Geist Regular from space to tilde, in thousandths of the font size.
const WIDTHS: [u16; 95] = [
    250, 213, 346, 478, 629, 802, 620, 178, 274, 274, 430, 558, 201, 419, 201, 480, 663, 384, 619,
    613, 615, 626, 593, 524, 604, 593, 297, 297, 544, 540, 544, 559, 906, 668, 680, 703, 694, 603,
    590, 700, 713, 270, 597, 640, 580, 877, 743, 739, 650, 733, 672, 640, 552, 689, 667, 945, 606,
    576, 544, 347, 455, 347, 426, 557, 248, 551, 595, 546, 595, 561, 395, 594, 581, 244, 260, 590,
    267, 877, 581, 573, 595, 595, 379, 520, 392, 575, 536, 819, 585, 537, 537, 389, 264, 389, 523,
];

/// Room for the caret, and for what kerning changes.
const SLACK: f32 = 0.12;

/// The size of a text. `width` is where lines break; without one, only the user breaks them.
pub fn room(text: &str, font_size: f32, width: Option<f32>) -> Size {
    let lines = lines(text, font_size, width.unwrap_or(f32::INFINITY));
    let longest = lines
        .iter()
        .map(|line| length(line, font_size))
        .fold(0.0, f32::max);
    Size::new(
        width.unwrap_or(longest + SLACK * font_size),
        lines.len() as f32 * font_size * LINE_HEIGHT,
    )
}

/// The lines to draw, at least one. Breaks between words, or inside those longer than a line.
pub fn lines(text: &str, font_size: f32, width: f32) -> Vec<&str> {
    text.split('\n')
        .flat_map(|paragraph| broken(paragraph, font_size, width))
        .collect()
}

fn broken(paragraph: &str, font_size: f32, width: f32) -> Vec<&str> {
    let mut lines = Vec::new();
    // Where the line starts, and after which space it could end.
    let (mut start, mut space) = (0, None);
    let mut used = 0.0;
    for (index, letter) in paragraph.char_indices() {
        used += advance(letter) * font_size;
        if letter == ' ' {
            // Spaces at the end of a line may stick out.
            space = Some(index + 1);
            continue;
        }
        while used > width && index > start {
            let end = space.take().unwrap_or(index);
            lines.push(paragraph[start..end].trim_end());
            start = end;
            used = length(&paragraph[start..index + letter.len_utf8()], font_size);
        }
    }
    lines.push(&paragraph[start..]);
    lines
}

fn length(line: &str, font_size: f32) -> f32 {
    line.chars().map(advance).sum::<f32>() * font_size
}

fn advance(letter: char) -> f32 {
    let thousandths = match letter {
        ' '..='~' => WIDTHS[letter as usize - ' ' as usize],
        // Combining accents, joiners, variants.
        '\u{300}'..='\u{36f}' | '\u{200b}'..='\u{200d}' | '\u{fe00}'..='\u{fe0f}' => 0,
        '\u{a0}' | 'ì'..='ï' | 'Ì'..='Ï' => 260,
        '’' | '‘' => 203,
        '“' | '”' => 346,
        '—' | 'æ' | 'Æ' | 'œ' | 'Œ' => 960,
        // Ideographs, kana, hangul, emoji: as wide as high.
        '\u{1100}'..='\u{115f}'
        | '\u{2e80}'..='\u{9fff}'
        | '\u{ac00}'..='\u{d7a3}'
        | '\u{f900}'..='\u{faff}'
        | '\u{ff00}'..='\u{ff60}' => 1000,
        '\u{1f000}'..='\u{1ffff}' => 1250,
        _ if letter.is_uppercase() => 690,
        _ => 580,
    };
    f32::from(thousandths) / 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn a_text_is_as_wide_as_its_longest_line() {
        let short = room("Lisbon", 20.0, None);
        let long = room("Lisbon\nand its hills", 20.0, None);
        assert!(long.width > short.width);
        assert!((long.height - 2.0 * short.height).abs() < 0.01);
    }

    #[test]
    fn lines_break_between_words() {
        let width = room("a quiet", 20.0, None).width;
        assert_eq!(lines("a quiet garden", 20.0, width), ["a quiet", "garden"]);
    }

    #[test]
    fn a_word_longer_than_a_line_is_cut() {
        assert_eq!(lines("oooooo", 10.0, 12.0), ["oo", "oo", "oo"]);
    }

    #[test]
    fn an_empty_text_still_has_a_line() {
        assert_eq!(lines("", 20.0, 100.0), [""]);
        assert_eq!(lines("a\n", 20.0, 100.0), ["a", ""]);
    }

    proptest! {
        #[test]
        fn no_letter_is_lost_and_no_line_is_too_long(
            text in "[a-zA-Zéà日🙂 \n]{0,60}",
            width in 30.0_f32..400.0,
        ) {
            let lines = lines(&text, 20.0, width);
            let letters = |text: &str| text.chars().filter(|c| !c.is_whitespace()).collect::<String>();
            prop_assert_eq!(letters(&lines.concat()), letters(&text));
            for line in lines {
                prop_assert!(length(line.trim_end(), 20.0) <= width + 0.01, "{line:?}");
            }
        }

        #[test]
        fn a_loose_text_only_breaks_where_the_user_did(text in "[a-zA-Z ]{1,30}(\n[a-z ]{1,30}){0,3}") {
            let size = room(&text, 17.0, None);
            let again = room(&text, 17.0, Some(size.width));
            prop_assert!((size.height - again.height).abs() < 0.01);
        }
    }
}
