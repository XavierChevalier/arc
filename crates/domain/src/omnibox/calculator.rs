//! A pocket calculator: `12.5 * (3 + 4)`, `80 + 20%`, `2^10`.
//!
//! It only speaks when the text is certainly arithmetic. Dates, phone numbers and numbers that
//! could mean two things (`1,234`) get no answer rather than a wrong one.

const MAX_LEN: usize = 200;
/// The parser calls itself for each level; pasted text must not exhaust the stack.
const MAX_DEPTH: usize = 40;
const SIGNIFICANT_DIGITS: i32 = 12;

/// The result of the expression, written with the decimal separator that the user typed.
pub(super) fn evaluate(text: &str) -> Option<String> {
    if text.len() > MAX_LEN || looks_like_a_date(text) {
        return None;
    }
    let (tokens, decimal_comma) = tokenized(text)?;
    let has_operator = tokens
        .windows(2)
        .any(|pair| matches!(pair, [left, Token::Sign(_)] if left.ends_value()));
    if !has_operator {
        return None;
    }
    let mut parser = Parser {
        tokens: &tokens,
        depth: 0,
    };
    let value = parser.sum()?;
    if !parser.tokens.is_empty() || !value.is_finite() {
        return None;
    }
    let result = written(value);
    Some(if decimal_comma {
        result.replace('.', ",")
    } else {
        result
    })
}

/// `2024-12-21`, `21/12/2024`, `555-12-34`: numbers joined twice by the same sign, no spaces.
fn looks_like_a_date(text: &str) -> bool {
    ['-', '/', '.'].iter().any(|sign| {
        let parts: Vec<&str> = text.trim().split(*sign).collect();
        parts.len() >= 3
            && parts
                .iter()
                .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Token {
    Number(f64),
    /// One of `+ - * / ^`.
    Sign(char),
    Percent,
    Open,
    Close,
}

impl Token {
    fn ends_value(self) -> bool {
        matches!(self, Self::Number(_) | Self::Percent | Self::Close)
    }
}

fn tokenized(text: &str) -> Option<(Vec<Token>, bool)> {
    let mut tokens = Vec::new();
    let mut decimal_comma = false;
    let mut rest = text.trim_start();
    while let Some(c) = rest.chars().next() {
        let mut len = c.len_utf8();
        tokens.push(match c {
            '0'..='9' | '.' | ',' => {
                len = rest
                    .find(|c: char| !c.is_ascii_digit() && c != '.' && c != ',')
                    .unwrap_or(rest.len());
                let (value, comma) = number(&rest[..len])?;
                decimal_comma |= comma;
                Token::Number(value)
            }
            '+' => Token::Sign('+'),
            '-' | '−' => Token::Sign('-'),
            '*' | '×' | '·' => Token::Sign('*'),
            '/' | '÷' => Token::Sign('/'),
            '^' => Token::Sign('^'),
            '%' => Token::Percent,
            '(' => Token::Open,
            ')' => Token::Close,
            _ => return None,
        });
        rest = rest[len..].trim_start();
    }
    Some((tokens, decimal_comma))
}

/// Reads digits with `.` and `,`, one of which may group thousands. Tells whether the comma was
/// the decimal separator.
fn number(text: &str) -> Option<(f64, bool)> {
    let last_separator = text.rfind(['.', ',']);
    let Some(last) = last_separator else {
        // "06" belongs to a phone number or a date.
        let is_padded = text.len() > 1 && text.starts_with('0');
        return (!is_padded).then(|| text.parse().ok())?.map(|n| (n, false));
    };
    let separator = text.as_bytes()[last];
    let (before, after) = (&text[..last], &text[last + 1..]);
    let is_repeated = before.bytes().any(|b| b == separator);
    if is_repeated {
        // 1,000,000: every separator groups thousands.
        let digits = ungrouped(text, char::from(separator))?;
        return digits.parse().ok().map(|n| (n, false));
    }
    let other = if separator == b',' { '.' } else { ',' };
    let has_groups = before.contains(other);
    if separator == b',' && !has_groups && after.len() == 3 && !before.starts_with('0') {
        // One thousand and something, or one and something? It depends on the reader.
        return None;
    }
    let whole = if has_groups {
        ungrouped(before, other)?
    } else {
        before.to_owned()
    };
    if whole.is_empty() && after.is_empty() {
        return None;
    }
    let value = format!("0{whole}.{after}0").parse().ok()?;
    Some((value, separator == b','))
}

/// Removes separators of thousands, if they are where they should be.
fn ungrouped(text: &str, separator: char) -> Option<String> {
    let mut groups = text.split(separator);
    let first = groups.next()?;
    let well_placed = (1..=3).contains(&first.len()) && groups.all(|group| group.len() == 3);
    let digits = text.replace(separator, "");
    (well_placed && digits.bytes().all(|b| b.is_ascii_digit())).then_some(digits)
}

/// Recursive descent, one method per level of precedence.
struct Parser<'a> {
    tokens: &'a [Token],
    depth: usize,
}

impl Parser<'_> {
    fn next_if(&mut self, wanted: impl Fn(Token) -> bool) -> Option<Token> {
        let (first, rest) = self.tokens.split_first()?;
        wanted(*first).then(|| {
            self.tokens = rest;
            *first
        })
    }

    fn sign(&mut self, signs: &str) -> Option<char> {
        match self.next_if(|token| matches!(token, Token::Sign(sign) if signs.contains(sign)))? {
            Token::Sign(sign) => Some(sign),
            _ => None,
        }
    }

    fn sum(&mut self) -> Option<f64> {
        let mut total = self.product()?.0;
        while let Some(sign) = self.sign("+-") {
            let (value, is_percentage) = self.product()?;
            // 80 + 20% adds a fifth of 80, as on any pocket calculator.
            let value = if is_percentage { total * value } else { value };
            total = if sign == '+' {
                total + value
            } else {
                total - value
            };
        }
        Some(total)
    }

    /// The value, and whether it is a lone percentage.
    fn product(&mut self) -> Option<(f64, bool)> {
        let (mut total, mut is_percentage) = self.signed()?;
        while let Some(sign) = self.sign("*/") {
            let (value, _) = self.signed()?;
            is_percentage = false;
            total = if sign == '*' {
                total * value
            } else {
                total / value
            };
        }
        Some((total, is_percentage))
    }

    fn signed(&mut self) -> Option<(f64, bool)> {
        // Every recursion goes through here.
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return None;
        }
        let value = match self.sign("+-") {
            Some('-') => self.signed().map(|(value, percent)| (-value, percent)),
            Some(_) => self.signed(),
            None => self.power(),
        };
        self.depth -= 1;
        value
    }

    fn power(&mut self) -> Option<(f64, bool)> {
        let (base, is_percentage) = self.percentage()?;
        if self.sign("^").is_none() {
            return Some((base, is_percentage));
        }
        let (exponent, _) = self.signed()?;
        Some((base.powf(exponent), false))
    }

    fn percentage(&mut self) -> Option<(f64, bool)> {
        let value = self.atom()?;
        let is_percentage = self.next_if(|token| token == Token::Percent).is_some();
        Some((
            if is_percentage { value / 100.0 } else { value },
            is_percentage,
        ))
    }

    fn atom(&mut self) -> Option<f64> {
        let token = self.next_if(|token| matches!(token, Token::Number(_) | Token::Open))?;
        if let Token::Number(value) = token {
            return Some(value);
        }
        let value = self.sum()?;
        self.next_if(|token| token == Token::Close)?;
        Some(value)
    }
}

/// Hides the noise of binary fractions: `0.1 + 0.2` is `0.3`.
fn written(value: f64) -> String {
    if value == 0.0 {
        return "0".into();
    }
    let magnitude = value.abs().log10().floor() as i32;
    if !(-9..15).contains(&magnitude) {
        let precision = usize::try_from(SIGNIFICANT_DIGITS - 1).unwrap_or_default();
        let text = format!("{value:.precision$e}");
        let (mantissa, exponent) = text.split_once('e').unwrap_or((&text, "0"));
        return format!("{}e{exponent}", without_final_zeros(mantissa));
    }
    let decimals = usize::try_from(SIGNIFICANT_DIGITS - 1 - magnitude).unwrap_or_default();
    without_final_zeros(&format!("{value:.decimals$}")).to_owned()
}

fn without_final_zeros(number: &str) -> &str {
    if number.contains('.') {
        number.trim_end_matches('0').trim_end_matches('.')
    } else {
        number
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn expressions_are_evaluated_with_the_usual_priorities() {
        for (text, result) in [
            ("1+2", "3"),
            ("2 + 3 * 4", "14"),
            ("(2 + 3) * 4", "20"),
            ("2 ^ 3 ^ 2", "512"),
            ("-2 ^ 2 + 1", "-3"),
            ("2 * -3", "-6"),
            ("10 / 4", "2.5"),
            ("0.1 + 0.2", "0.3"),
            ("1 / 3", "0.333333333333"),
            ("12 × 3 ÷ 4 − 1", "8"),
            ("999999999999 * 10", "9999999999990"),
            ("2 ^ 100", "1.26765060023e30"),
            ("5 - 5", "0"),
            (".5 * 4", "2"),
        ] {
            assert_eq!(evaluate(text).as_deref(), Some(result), "{text}");
        }
    }

    #[test]
    fn a_percentage_applies_to_what_is_before_it() {
        for (text, result) in [
            ("200 * 15%", "30"),
            ("80 + 20%", "96"),
            ("80 - 25%", "60"),
            ("50% * 50%", "0.25"),
        ] {
            assert_eq!(evaluate(text).as_deref(), Some(result), "{text}");
        }
    }

    #[test]
    fn both_decimal_separators_are_understood() {
        for (text, result) in [
            ("1,5 * 3", "4,5"),
            ("1.5 * 3", "4.5"),
            ("1,234.5 * 2", "2469"),
            ("1.234,5 + 0", "1234,5"),
            ("1,000,000 / 2", "500000"),
            ("0,125 * 8", "1"),
        ] {
            assert_eq!(evaluate(text).as_deref(), Some(result), "{text}");
        }
        assert_eq!(evaluate("1,234 * 2"), None, "one thousand or one?");
    }

    #[test]
    fn what_is_not_arithmetic_has_no_answer() {
        for text in [
            "",
            "42",
            "-5",
            "(5)",
            "50%",
            "2024-12-21",
            "21/12/2024",
            "192.168.1.1",
            "06-12",
            "+33 1 23 45",
            "c++",
            "1 +",
            "(1 + 2",
            "1 + 2)",
            "1 2 + 3",
            "10 % 3",
            "1/0",
            "0/0",
            "1.2.3 + 1",
            "x + 1",
            ". + 1",
            "10 ^ 999",
        ] {
            assert_eq!(evaluate(text), None, "{text}");
        }
    }

    #[test]
    fn a_long_sum_is_not_a_deep_one() {
        let sum = format!("1{}", "+1".repeat(99));
        assert_eq!(evaluate(&sum).as_deref(), Some("100"));
    }

    #[test]
    fn deep_nesting_is_given_up_without_harm() {
        let nested = format!("{}1{}+1", "(".repeat(90), ")".repeat(90));
        assert_eq!(evaluate(&nested), None);
        assert_eq!(evaluate(&format!("1{}1", "-".repeat(190))), None);
    }

    proptest! {
        #[test]
        fn integers_are_computed_exactly(a in -9_999_i64..9_999, b in -9_999_i64..9_999) {
            prop_assert_eq!(evaluate(&format!("{a} * {b}")), Some((a * b).to_string()));
            prop_assert_eq!(evaluate(&format!("{a} + {b}")), Some((a + b).to_string()));
        }

        #[test]
        fn any_text_is_safe(text in "[0-9+*/^%()., -]{0,40}") {
            let _ = evaluate(&text);
        }
    }
}
