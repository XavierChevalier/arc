//! Is it safe to show a host name in its own script?
//!
//! `раураl.com` written with Cyrillic letters looks like a well-known name. Such labels stay in
//! their unmistakable `xn--` form. The rules follow the "highly restrictive" profile of Unicode
//! TR 39: one script per label, except the mixes that East Asian writing needs.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Script {
    /// Digits and hyphens belong to every script.
    Common,
    Latin,
    Greek,
    Cyrillic,
    Han,
    Kana,
    Bopomofo,
    Hangul,
    /// A script with no look-alikes to mix with; the number is the start of its block.
    Other(u32),
    /// Rare or historic letters: never shown.
    Unknown,
}

/// Letters drawn like a Latin one. A label made only of these could be read as Latin.
const LATIN_LOOKALIKES: &str = "авеорсухіјѕһкпгьъмтԁԛԝӏѵѡοανρυικγχωτ";

/// Strokes that pass for the slash that ends a host name.
const SLASH_LOOKALIKES: &str = "ノソゾンー一丿〆";

/// Latin letters easily taken for a plainer one.
const DECEPTIVE_LATIN: &str = "ıĸŀŉſ";

const BLOCKS: &[(u32, u32, Script)] = &[
    (0x00df, 0x017f, Script::Latin),
    (0x01a0, 0x01a1, Script::Latin),
    (0x01af, 0x01b0, Script::Latin),
    (0x0218, 0x021b, Script::Latin),
    (0x0370, 0x03ff, Script::Greek),
    (0x0400, 0x052f, Script::Cyrillic),
    (0x0531, 0x058f, Script::Other(0x0531)),
    (0x0590, 0x05ff, Script::Other(0x0590)),
    (0x0600, 0x06ff, Script::Other(0x0600)),
    (0x0900, 0x097f, Script::Other(0x0900)),
    (0x0980, 0x09ff, Script::Other(0x0980)),
    (0x0a00, 0x0a7f, Script::Other(0x0a00)),
    (0x0a80, 0x0aff, Script::Other(0x0a80)),
    (0x0b00, 0x0b7f, Script::Other(0x0b00)),
    (0x0b80, 0x0bff, Script::Other(0x0b80)),
    (0x0c00, 0x0c7f, Script::Other(0x0c00)),
    (0x0c80, 0x0cff, Script::Other(0x0c80)),
    (0x0d00, 0x0d7f, Script::Other(0x0d00)),
    (0x0d80, 0x0dff, Script::Other(0x0d80)),
    (0x0e00, 0x0e7f, Script::Other(0x0e00)),
    (0x0e80, 0x0eff, Script::Other(0x0e80)),
    (0x10d0, 0x10ff, Script::Other(0x10d0)),
    (0x1200, 0x137f, Script::Other(0x1200)),
    (0x1780, 0x17ff, Script::Other(0x1780)),
    (0x1ea0, 0x1eff, Script::Latin),
    (0x3005, 0x3007, Script::Han),
    (0x3041, 0x30ff, Script::Kana),
    (0x3105, 0x312f, Script::Bopomofo),
    (0x3400, 0x4dbf, Script::Han),
    (0x4e00, 0x9fff, Script::Han),
    (0xac00, 0xd7a3, Script::Hangul),
];

fn script_of(c: char) -> Script {
    match c {
        '0'..='9' | '-' | '_' => Script::Common,
        'a'..='z' | 'A'..='Z' => Script::Latin,
        _ if DECEPTIVE_LATIN.contains(c) => Script::Unknown,
        _ => BLOCKS
            .iter()
            .find(|(first, last, _)| (*first..=*last).contains(&u32::from(c)))
            .map_or(Script::Unknown, |(_, _, script)| *script),
    }
}

/// `label` is one dot-separated part of a host in Unicode form, `top` the last part.
pub(super) fn is_safe_to_show(label: &str, top: &str) -> bool {
    let mut scripts: Vec<Script> = Vec::new();
    for script in label.chars().map(script_of) {
        if script != Script::Common && !scripts.contains(&script) {
            scripts.push(script);
        }
    }
    can_be_mixed(&scripts)
        && !reads_as_latin(label, &scripts, top)
        && !(scripts.contains(&Script::Latin) && has_slash_lookalike(label))
}

fn can_be_mixed(scripts: &[Script]) -> bool {
    let all_in = |allowed: &[Script]| scripts.iter().all(|script| allowed.contains(script));
    !scripts.contains(&Script::Unknown)
        && (scripts.len() <= 1
            || all_in(&[Script::Latin, Script::Han, Script::Kana])
            || all_in(&[Script::Latin, Script::Han, Script::Hangul])
            || all_in(&[Script::Latin, Script::Han, Script::Bopomofo]))
}

/// A whole label of look-alikes is honest only where the script is at home, as in `сахар.рф`.
fn reads_as_latin(label: &str, scripts: &[Script], top: &str) -> bool {
    let &[script @ (Script::Greek | Script::Cyrillic)] = scripts else {
        return false;
    };
    let at_home = top.chars().any(|c| script_of(c) == script);
    !at_home
        && label
            .chars()
            .filter(|c| script_of(*c) != Script::Common)
            .all(|c| LATIN_LOOKALIKES.contains(c))
}

fn has_slash_lookalike(label: &str) -> bool {
    let chars: Vec<char> = label.chars().collect();
    chars.windows(2).any(|pair| {
        pair.iter().any(|c| SLASH_LOOKALIKES.contains(*c))
            && pair.iter().any(|c| script_of(*c) == Script::Latin)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn honest_names_are_shown_in_their_script() {
        for (label, top) in [
            ("münchen", "de"),
            ("việtnam", "vn"),
            ("пример", "com"),
            ("сахар", "рф"),
            ("рф", "рф"),
            ("παράδειγμα", "gr"),
            ("例え", "jp"),
            ("東京tokyo", "jp"),
            ("カフェ", "jp"),
            ("한국", "kr"),
            ("مثال", "com"),
            ("ตัวอย่าง", "com"),
            ("example-1", "com"),
        ] {
            assert!(is_safe_to_show(label, top), "{label}.{top}");
        }
    }

    #[test]
    fn labels_that_mix_scripts_are_not_shown() {
        for label in ["pаypal", "exаmple", "googΙe", "αpple", "abcкириллица"] {
            assert!(!is_safe_to_show(label, "com"), "{label}");
        }
    }

    #[test]
    fn labels_that_read_as_latin_are_not_shown() {
        for label in ["аррӏе", "сосо", "орега1", "ννν"] {
            assert!(!is_safe_to_show(label, "com"), "{label}");
        }
    }

    #[test]
    fn strokes_that_pass_for_a_slash_are_not_shown_next_to_latin() {
        assert!(!is_safe_to_show("comノlogin", "jp"));
        assert!(!is_safe_to_show("com一login", "jp"));
        assert!(is_safe_to_show("ノート", "jp"));
    }

    #[test]
    fn deceptive_latin_letters_are_not_shown() {
        for label in ["ıcon", "ɡoogle", "waŀlet"] {
            assert!(!is_safe_to_show(label, "com"), "{label}");
        }
    }
}
