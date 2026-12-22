//! Character references, both ways.

/// Longest name decoded, `&thetasym;` and the like being of no use here.
const MAX_ENTITY_LENGTH: usize = 8;

/// The characters from U+00A0 to U+00FF, in order.
const LATIN_1: &str = "nbsp iexcl cent pound curren yen brvbar sect uml copy ordf laquo not shy \
    reg macr deg plusmn sup2 sup3 acute micro para middot cedil sup1 ordm raquo frac14 frac12 \
    frac34 iquest Agrave Aacute Acirc Atilde Auml Aring AElig Ccedil Egrave Eacute Ecirc Euml \
    Igrave Iacute Icirc Iuml ETH Ntilde Ograve Oacute Ocirc Otilde Ouml times Oslash Ugrave \
    Uacute Ucirc Uuml Yacute THORN szlig agrave aacute acirc atilde auml aring aelig ccedil \
    egrave eacute ecirc euml igrave iacute icirc iuml eth ntilde ograve oacute ocirc otilde \
    ouml divide oslash ugrave uacute ucirc uuml yacute thorn yuml";
const LATIN_1_START: u32 = 0xa0;

const OTHERS: [(&str, char); 24] = [
    ("amp", '&'),
    ("lt", '<'),
    ("gt", '>'),
    ("quot", '"'),
    ("apos", '\''),
    ("hellip", '…'),
    ("ndash", '–'),
    ("mdash", '—'),
    ("lsquo", '‘'),
    ("rsquo", '’'),
    ("sbquo", '‚'),
    ("ldquo", '“'),
    ("rdquo", '”'),
    ("bdquo", '„'),
    ("lsaquo", '‹'),
    ("rsaquo", '›'),
    ("bull", '•'),
    ("euro", '€'),
    ("trade", '™'),
    ("oelig", 'œ'),
    ("OElig", 'Œ'),
    ("rarr", '→'),
    ("larr", '←'),
    ("minus", '−'),
];

/// Replaces character references, each one once: `&amp;lt;` gives `&lt;`. Unknown ones are left
/// as they are.
pub(crate) fn decode_entities(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(position) = rest.find('&') {
        let (before, after) = rest.split_at(position);
        result.push_str(before);
        let name_end = after
            .bytes()
            .take(MAX_ENTITY_LENGTH + 2)
            .position(|byte| byte == b';');
        let decoded = name_end.and_then(|end| Some((entity(&after[1..end])?, end)));
        if let Some((c, end)) = decoded {
            result.push(c);
            rest = &after[end + 1..];
        } else {
            result.push('&');
            rest = &after[1..];
        }
    }
    result.push_str(rest);
    result
}

fn entity(name: &str) -> Option<char> {
    if let Some(number) = name.strip_prefix('#') {
        let code = match number.strip_prefix(['x', 'X']) {
            Some(digits) => u32::from_str_radix(digits, 16),
            None => number.parse(),
        };
        return char::from_u32(code.ok()?).filter(|c| *c != '\0');
    }
    let other = OTHERS.iter().find(|(other, _)| *other == name);
    other.map(|(_, c)| *c).or_else(|| {
        let index = LATIN_1
            .split_ascii_whitespace()
            .position(|known| known == name)?;
        char::from_u32(LATIN_1_START + index as u32)
    })
}

/// Makes a text safe in the content of an element and in a quoted attribute.
pub(crate) fn escape(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => result.push_str("&amp;"),
            '<' => result.push_str("&lt;"),
            '>' => result.push_str("&gt;"),
            '"' => result.push_str("&quot;"),
            '\'' => result.push_str("&#39;"),
            _ => result.push(c),
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn entities_are_decoded_once() {
        assert_eq!(
            decode_entities("&eacute;t&#233; &amp;lt; &#x1F600; &yuml;&euro;"),
            "été &lt; 😀 ÿ€"
        );
    }

    #[test]
    fn what_is_not_an_entity_is_left_alone() {
        for text in [
            "AT&T",
            "a & b; c",
            "&unknown;",
            "&#xD800;",
            "&#0;",
            "&",
            "&;",
        ] {
            assert_eq!(decode_entities(text), text);
        }
    }

    proptest! {
        #[test]
        fn escaped_text_is_read_back(text in any::<String>()) {
            prop_assert_eq!(decode_entities(&escape(&text)), text);
        }
    }
}
