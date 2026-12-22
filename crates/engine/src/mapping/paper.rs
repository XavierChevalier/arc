/// Paper a page is laid out for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Paper {
    A4,
    Letter,
}

impl Paper {
    /// North America and a few neighbours use Letter, everybody else uses A4.
    pub(crate) fn for_locale(locale: &str) -> Self {
        let region = locale
            .rsplit(['-', '_'])
            .next()
            .unwrap_or_default()
            .to_ascii_uppercase();
        let letter = ["US", "CA", "MX", "PH", "CL", "CO", "VE"].contains(&region.as_str())
            || locale.eq_ignore_ascii_case("en");
        if letter { Self::Letter } else { Self::A4 }
    }

    /// Width and height in inches.
    pub(crate) fn inches(self) -> (f64, f64) {
        match self {
            Self::A4 => (8.27, 11.69),
            Self::Letter => (8.5, 11.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paper_follows_the_region() {
        assert_eq!(Paper::for_locale("en-US"), Paper::Letter);
        assert_eq!(Paper::for_locale("fr-CA"), Paper::Letter);
        assert_eq!(Paper::for_locale("fr"), Paper::A4);
        assert_eq!(Paper::for_locale("en-GB"), Paper::A4);
    }
}
