//! What was asked on the command line and in the environment.

use crate::failure::{Failure, Result};
use std::path::PathBuf;

/// Debian wants somebody to write to. Nobody can be reached there until the project has an address.
const NOBODY: &str = "Solstice <packages@solstice.invalid>";
const SECONDS_IN_A_DAY: u64 = 24 * 60 * 60;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Request {
    /// Optimised for users, rather than built quickly for tests.
    pub(crate) release: bool,
    pub(crate) output: PathBuf,
    /// Date of everything that is written, in seconds since 1970.
    pub(crate) date: u64,
    pub(crate) maintainer: String,
    pub(crate) signature: Signature,
}

/// How macOS packages are signed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Signature {
    /// Name of a Developer ID in the keychain. Without one, the packages only open on the machine
    /// that made them, or after the user insisted.
    pub(crate) identity: Option<String>,
    /// Name of the credentials with which Apple is asked to check the packages.
    pub(crate) notary: Option<String>,
}

impl Request {
    /// `now` is used unless the environment gives a date, as packagers do to build the same
    /// package twice.
    pub(crate) fn parse(
        arguments: &[String],
        variable: impl Fn(&str) -> Option<String>,
        now: u64,
    ) -> Result<Self> {
        let given = |name: &str| variable(name).filter(|value| !value.trim().is_empty());
        let date = given("SOURCE_DATE_EPOCH").map(|date| {
            date.parse()
                .map_err(|_| Failure::Refused(format!("SOURCE_DATE_EPOCH is not a date: {date}")))
        });
        let mut request = Self {
            release: false,
            output: "dist".into(),
            date: date.unwrap_or(Ok(now))?,
            maintainer: given("SOLSTICE_MAINTAINER").unwrap_or_else(|| NOBODY.into()),
            signature: Signature {
                identity: given("SOLSTICE_SIGNING_IDENTITY"),
                notary: given("SOLSTICE_NOTARY_PROFILE"),
            },
        };
        let mut arguments = arguments.iter();
        while let Some(argument) = arguments.next() {
            match argument.as_str() {
                "--release" => request.release = true,
                "--output" => {
                    let path = arguments.next();
                    let path =
                        path.ok_or_else(|| Failure::Refused("--output needs a path".into()))?;
                    request.output = path.into();
                }
                other => return Err(Failure::Refused(format!("{other} is not an option"))),
            }
        }
        Ok(request)
    }

    /// The date as `2026-12-21`.
    pub(crate) fn day(&self) -> String {
        let (year, month, day) = calendar(self.date / SECONDS_IN_A_DAY);
        format!("{year:04}-{month:02}-{day:02}")
    }
}

/// Year, month and day from a number of days since 1970, in the Gregorian calendar.
fn calendar(mut days: u64) -> (u64, u64, u64) {
    let is_leap = |year: u64| {
        year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400))
    };
    let mut year = 1970;
    while days >= 365 + u64::from(is_leap(year)) {
        days -= 365 + u64::from(is_leap(year));
        year += 1;
    }
    let february = 28 + u64::from(is_leap(year));
    let mut month = 1;
    for length in [31, february, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31] {
        if days < length {
            break;
        }
        days -= length;
        month += 1;
    }
    (year, month, days + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str, environment: &[(&str, &str)]) -> Result<Request> {
        let arguments: Vec<String> = line.split_whitespace().map(str::to_owned).collect();
        let variable = |name: &str| {
            let found = environment.iter().find(|(known, _)| *known == name);
            found.map(|(_, value)| (*value).to_owned())
        };
        Request::parse(&arguments, variable, 1_000)
    }

    #[test]
    fn a_plain_request_is_for_tests_and_signed_by_nobody() {
        let request = parse("", &[]).unwrap();
        assert!(!request.release);
        assert_eq!(request.output, PathBuf::from("dist"));
        assert_eq!(
            (request.date, request.signature),
            (1_000, Signature::default())
        );
    }

    #[test]
    fn options_are_followed_and_mistakes_are_told() {
        let request = parse("--output /elsewhere --release", &[]).unwrap();
        assert!(request.release);
        assert_eq!(request.output, PathBuf::from("/elsewhere"));
        assert!(parse("--output", &[]).is_err());
        assert!(parse("--relaese", &[]).is_err());
    }

    #[test]
    fn the_environment_gives_the_date_and_the_signature() {
        let environment = [
            ("SOURCE_DATE_EPOCH", "42"),
            ("SOLSTICE_SIGNING_IDENTITY", "Developer ID Application: Ada"),
            // What a workflow gives when the secret does not exist.
            ("SOLSTICE_NOTARY_PROFILE", ""),
        ];
        let request = parse("", &environment).unwrap();
        assert_eq!(request.date, 42);
        let identity = request.signature.identity.as_deref();
        assert_eq!(identity, Some("Developer ID Application: Ada"));
        assert_eq!(request.signature.notary, None);
        assert!(parse("", &[("SOURCE_DATE_EPOCH", "yesterday")]).is_err());
    }

    #[test]
    fn seconds_become_days_of_the_calendar() {
        for (date, day) in [
            (0_u64, "1970-01-01"),
            (86_399, "1970-01-01"),
            (951_782_400, "2000-02-29"),
            (1_735_603_200, "2024-12-31"),
            (1_797_811_200, "2026-12-21"),
            (4_107_542_400, "2100-03-01"),
        ] {
            let request = parse("", &[("SOURCE_DATE_EPOCH", &date.to_string())]).unwrap();
            assert_eq!(request.day(), day);
        }
    }
}
