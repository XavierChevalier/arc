//! From bytes to text. Old feeds are not all in UTF-8.

use std::borrow::Cow;

/// How far to look for `encoding="…"`: it belongs to the first line.
const DECLARATION_BYTES: usize = 200;

/// What windows-1252 puts where ISO-8859-1 has control characters. The names are used one for
/// the other so often that browsers treat both as windows-1252.
const WINDOWS_1252: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}',
    '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
];

/// Decodes a document from its byte order mark or its XML declaration; UTF-8 otherwise. Never
/// fails: what cannot be decoded shows as a replacement character.
pub(super) fn decode(bytes: &[u8]) -> Cow<'_, str> {
    match bytes {
        [0xef, 0xbb, 0xbf, rest @ ..] => String::from_utf8_lossy(rest),
        [0xff, 0xfe, rest @ ..] => Cow::Owned(decode_utf16(rest, u16::from_le_bytes)),
        [0xfe, 0xff, rest @ ..] => Cow::Owned(decode_utf16(rest, u16::from_be_bytes)),
        _ if declares_western(bytes) => Cow::Owned(bytes.iter().copied().map(western).collect()),
        _ => String::from_utf8_lossy(bytes),
    }
}

fn decode_utf16(bytes: &[u8], unit: fn([u8; 2]) -> u16) -> String {
    let units = bytes.as_chunks().0.iter().copied().map(unit);
    char::decode_utf16(units)
        .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
}

fn declares_western(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(DECLARATION_BYTES)];
    let head = String::from_utf8_lossy(head).to_ascii_lowercase();
    let Some((declaration, _)) = head.split_once("?>") else {
        return false;
    };
    [
        "iso-8859-1",
        "iso-8859-15",
        "windows-1252",
        "latin1",
        "latin-1",
    ]
    .iter()
    .any(|name| {
        declaration.contains(&format!("encoding=\"{name}\""))
            || declaration.contains(&format!("encoding='{name}'"))
    })
}

fn western(byte: u8) -> char {
    match byte {
        0x80..=0x9f => WINDOWS_1252[usize::from(byte - 0x80)],
        _ => char::from(byte),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn plain_bytes_are_utf_8() {
        assert_eq!(decode("été".as_bytes()), "été");
        assert_eq!(decode(b"\xef\xbb\xbfa"), "a");
    }

    #[test]
    fn a_declared_western_encoding_is_respected() {
        let decoded = decode(b"<?xml version='1.0' encoding='ISO-8859-1'?>\xe9t\xe9 \x80 \x93");
        assert!(decoded.ends_with("été € “"), "{decoded}");
    }

    #[test]
    fn a_byte_order_mark_wins_over_everything() {
        assert_eq!(decode(b"\xff\xfeA\0\xe9\0"), "Aé");
        assert_eq!(decode(b"\xfe\xff\0A\0\xe9"), "Aé");
    }

    proptest! {
        #[test]
        fn arbitrary_bytes_never_panic(bytes in any::<Vec<u8>>()) {
            let _ = decode(&bytes);
        }
    }
}
