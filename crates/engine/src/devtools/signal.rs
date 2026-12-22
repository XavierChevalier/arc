//! What the script in our isolated world tells us.
//!
//! Pages cannot reach that world, but a renderer taken over by an attacker can forge anything, so
//! each message is treated as hostile: its size is checked before it is parsed, unknown shapes are
//! refused, and text is bounded and cleaned.

use crate::mapping::text::clean;
use serde::Deserialize;

const LARGEST_MESSAGE: usize = 128 * 1024;
/// A whole document, with its drawings.
const LARGEST_COPY: usize = 32 * 1024 * 1024;
const LONGEST_USERNAME: usize = 320;
const LONGEST_PASSWORD: usize = 1024;
const LONGEST_SELECTOR: usize = 2048;
const LONGEST_TITLE: usize = 256;
const LONGEST_NAME: usize = 128;
const MOST_NAMES: usize = 2000;
/// A video longer than this in one direction is cut to it.
const STRANGEST_SHAPE: f32 = 8.0;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub(crate) enum Signal {
    LoginForm {},
    Login {
        username: String,
        password: String,
    },
    Media {
        media: Option<MediaReport>,
        audible: bool,
    },
    /// No selector when the user gave up.
    Picked {
        selector: Option<String>,
    },
    /// The user followed a link out of the site the page is kept on.
    Departure {
        url: String,
    },
    /// The page called `print()`.
    Print {},
    /// A frame did, and sends a copy of itself.
    PrintFrame {
        html: String,
    },
    /// Something went that far, in pixels of the screen.
    Scrolled {
        x: i32,
        y: i32,
    },
    /// A wheel went sideways: whether the page had a use for it.
    Sideways {
        used: bool,
    },
    /// Classes and identifiers seen in the document, for generic cosmetic filters.
    Names {
        classes: Vec<String>,
        ids: Vec<String>,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct MediaReport {
    pub(crate) playing: bool,
    pub(crate) title: String,
    pub(crate) artist: String,
    /// Width and height of the video, if there is one.
    pub(crate) video: Option<(u32, u32)>,
}

impl MediaReport {
    /// Width over height, within what a player can be given.
    pub(crate) fn aspect_ratio(&self) -> Option<f32> {
        let (width, height) = self
            .video
            .filter(|(width, height)| *width > 0 && *height > 0)?;
        Some((width as f32 / height as f32).clamp(1.0 / STRANGEST_SHAPE, STRANGEST_SHAPE))
    }
}

/// Reads a message, or drops it if it is not exactly what our script would send.
pub(crate) fn read(payload: &str) -> Option<Signal> {
    let is_copy = payload.starts_with(r#"{"kind":"print-frame","#);
    if payload.len()
        > if is_copy {
            LARGEST_COPY
        } else {
            LARGEST_MESSAGE
        }
    {
        return None;
    }
    let signal = serde_json::from_str(payload).ok()?;
    match signal {
        Signal::LoginForm {} => Some(Signal::LoginForm {}),
        Signal::Print {} => Some(Signal::Print {}),
        Signal::Scrolled { x, y } => Some(Signal::Scrolled { x, y }),
        Signal::Sideways { used } => Some(Signal::Sideways { used }),
        // Judged like any address a page asks for.
        Signal::Departure { url } => Some(Signal::Departure { url }),
        // Only ever shown to Chromium, in a page that cannot run anything.
        Signal::PrintFrame { html } => Some(Signal::PrintFrame { html }),
        // A password is kept as is or not at all: a trimmed one would be silently wrong.
        Signal::Login { username, password } => {
            let fits = !password.is_empty() && password.chars().count() <= LONGEST_PASSWORD;
            fits.then(|| Signal::Login {
                username: clean(&username, LONGEST_USERNAME),
                password,
            })
        }
        Signal::Media { media, audible } => Some(Signal::Media {
            media: media.map(|report| MediaReport {
                title: clean(&report.title, LONGEST_TITLE),
                artist: clean(&report.artist, LONGEST_TITLE),
                ..report
            }),
            audible,
        }),
        Signal::Picked { selector: None } => Some(Signal::Picked { selector: None }),
        Signal::Picked {
            selector: Some(selector),
        } => is_plain_selector(&selector).then_some(Signal::Picked {
            selector: Some(selector),
        }),
        Signal::Names { classes, ids } => Some(Signal::Names {
            classes: names(classes),
            ids: names(ids),
        }),
    }
}

/// The selector ends up in a style sheet: nothing in it may close the rule it is put in.
fn is_plain_selector(selector: &str) -> bool {
    !selector.trim().is_empty()
        && selector.chars().count() <= LONGEST_SELECTOR
        && !selector.contains(['{', '}', '<', ';', '@'])
        && !selector.contains("/*")
        && !selector.chars().any(char::is_control)
}

fn names(names: Vec<String>) -> Vec<String> {
    let fits = |name: &String| !name.is_empty() && name.len() <= LONGEST_NAME;
    names.into_iter().filter(fits).take(MOST_NAMES).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn a_login_is_read_with_its_password_untouched() {
        let signal = read(r#"{"kind":"login","username":" ada\n","password":" s3 cret "}"#);
        assert_eq!(
            signal,
            Some(Signal::Login {
                username: "ada".into(),
                password: " s3 cret ".into()
            })
        );
    }

    #[test]
    fn a_login_without_a_believable_password_is_dropped() {
        assert_eq!(
            read(r#"{"kind":"login","username":"ada","password":""}"#),
            None
        );
        let endless = "x".repeat(LONGEST_PASSWORD + 1);
        let message = format!(r#"{{"kind":"login","username":"ada","password":"{endless}"}}"#);
        assert_eq!(read(&message), None);
    }

    #[test]
    fn only_a_copy_of_a_document_may_be_long() {
        let long = "x".repeat(LARGEST_MESSAGE);
        let copy = format!(r#"{{"kind":"print-frame","html":"{long}"}}"#);
        assert_eq!(read(&copy), Some(Signal::PrintFrame { html: long.clone() }));
        let picked = format!(r#"{{"kind":"picked","selector":"{long}"}}"#);
        assert_eq!(read(&picked), None);
    }

    #[test]
    fn a_message_our_script_would_not_send_is_dropped() {
        for forged in [
            "",
            "null",
            "[]",
            r#"{"kind":"login-form","origin":"https://bank.example"}"#,
            r#"{"kind":"login","username":"ada","password":"x","origin":"https://bank.example"}"#,
            r#"{"kind":"run","script":"1"}"#,
        ] {
            assert_eq!(read(forged), None, "{forged}");
        }
    }

    #[test]
    fn an_oversized_message_is_not_even_parsed() {
        let message = format!(r#"{{"kind":"login-form"{}}}"#, " ".repeat(LARGEST_MESSAGE));
        assert_eq!(read(&message), None);
    }

    #[test]
    fn a_picked_selector_cannot_escape_a_style_sheet() {
        let picked = |selector: &str| {
            read(&serde_json::json!({ "kind": "picked", "selector": selector }).to_string())
        };
        assert!(picked("main > .card:nth-of-type(2)").is_some());
        assert_eq!(picked("a{}body{display:none}"), None);
        assert_eq!(picked("a;@import url(//x)"), None);
        assert_eq!(picked("   "), None);
    }

    #[test]
    fn giving_up_a_selection_is_not_an_error() {
        assert_eq!(
            read(r#"{"kind":"picked","selector":null}"#),
            Some(Signal::Picked { selector: None })
        );
    }

    #[test]
    fn a_title_cannot_flood_the_interface() {
        let title = "A".repeat(10_000);
        let message = serde_json::json!({
            "kind": "media",
            "audible": true,
            "media": { "playing": true, "title": title, "artist": "B\nC", "video": null },
        });
        let Some(Signal::Media {
            media: Some(media), ..
        }) = read(&message.to_string())
        else {
            panic!("a valid report was dropped");
        };
        assert_eq!(media.title.len(), LONGEST_TITLE);
        assert_eq!(media.artist, "BC");
    }

    #[test]
    fn a_video_has_the_shape_of_its_picture() {
        let shape = |video| {
            MediaReport {
                video,
                ..MediaReport::default()
            }
            .aspect_ratio()
        };
        assert_eq!(shape(Some((1920, 1080))), Some(16.0 / 9.0));
        assert_eq!(shape(Some((1, 0))), None);
        assert_eq!(shape(None), None);
    }

    proptest! {
        #[test]
        fn no_video_has_a_shape_that_breaks_a_player(width: u32, height: u32) {
            let report = MediaReport { video: Some((width, height)), ..MediaReport::default() };
            let ratio = report.aspect_ratio().unwrap_or(1.0);
            prop_assert!((0.1..=10.0).contains(&ratio), "a ratio of {ratio}");
        }

        #[test]
        fn no_message_makes_the_reader_panic(payload in ".*") {
            let _ = read(&payload);
        }

        #[test]
        fn names_are_bounded(classes in proptest::collection::vec(".{0,200}", 0..50)) {
            let message = serde_json::json!({ "kind": "names", "classes": classes, "ids": [] });
            let Some(Signal::Names { classes, .. }) = read(&message.to_string()) else {
                return Err(TestCaseError::fail("a valid report was dropped"));
            };
            prop_assert!(classes.iter().all(|name| !name.is_empty() && name.len() <= LONGEST_NAME));
        }
    }
}
