//! Giving tweaks to someone else, and receiving theirs.
//!
//! A shared file is written by a stranger. Styles are contained by the way they are compiled, but
//! a script can do anything on the site, in the name of the user. Scripts are therefore set
//! apart until the user accepts them.

use super::compile::{MAX_FONT_SCALE, MIN_FONT_SCALE};
use super::{FontChoice, TextCase, Tweak, normalize_host, safe_selector};
use crate::ids::{IdSequence, TweakId};
use crate::theme::Rgb;
use serde::{Deserialize, Serialize};

const FORMAT: &str = "solstice-tweaks";
const VERSION: u32 = 1;
const MAX_DOCUMENT_BYTES: usize = 2 * 1024 * 1024;
const MAX_TWEAKS: usize = 200;
const MAX_NAME_CHARS: usize = 120;
const MAX_HIDDEN: usize = 1_000;

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ShareError {
    #[error("the file is too large to be a list of tweaks")]
    TooLarge,
    #[error("the file is not a list of tweaks")]
    NotTweaks,
    #[error("the file was written by a newer version (format {0})")]
    TooRecent(u32),
    #[error("the file contains no tweak")]
    Empty,
    #[error("“{0}” is not a site")]
    InvalidHost(String),
    #[error("“{0}” does not designate an element")]
    InvalidSelector(String),
}

/// A tweak received from someone else.
#[derive(Clone, Debug, PartialEq)]
pub struct ImportedTweak {
    /// Ready to be used, without its script.
    pub tweak: Tweak,
    /// Code that came with the tweak. It must be shown to the user before it runs.
    pub withheld_script: Option<String>,
    /// The style sheet fetches files from the web, which tells their owner about each visit.
    pub loads_remote_files: bool,
}

impl ImportedTweak {
    /// The tweak with its script, once the user agreed to run it.
    pub fn trusting_script(self) -> Tweak {
        Tweak {
            script: self.withheld_script.unwrap_or_default(),
            ..self.tweak
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Header {
    format: String,
    version: u32,
}

#[derive(Serialize, Deserialize)]
struct Document {
    #[serde(flatten)]
    header: Header,
    tweaks: Vec<SharedTweak>,
}

/// What travels: neither the identifier nor the state, which only make sense at home.
#[derive(Serialize, Deserialize)]
#[serde(default)]
struct SharedTweak {
    name: String,
    host: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    tint: Option<Rgb>,
    saturation: f32,
    brightness: f32,
    contrast: f32,
    invert: bool,
    font: FontChoice,
    font_scale: f32,
    text_case: TextCase,
    hidden: Vec<String>,
    css: String,
    script: String,
}

impl Default for SharedTweak {
    fn default() -> Self {
        Self::from(&Tweak::new(TweakId(0), ""))
    }
}

impl From<&Tweak> for SharedTweak {
    fn from(tweak: &Tweak) -> Self {
        // JSON has no way to write a number that is not one.
        let finite = |value: f32, fallback: f32| if value.is_finite() { value } else { fallback };
        Self {
            name: tweak.name.clone(),
            host: tweak.host.clone(),
            tint: tweak.tint,
            saturation: finite(tweak.saturation, 0.0),
            brightness: finite(tweak.brightness, 0.0),
            contrast: finite(tweak.contrast, 0.0),
            invert: tweak.invert,
            font: tweak.font,
            font_scale: finite(tweak.font_scale, 1.0),
            text_case: tweak.text_case,
            hidden: tweak.hidden.clone(),
            css: tweak.css.clone(),
            script: tweak.script.clone(),
        }
    }
}

/// Writes tweaks as a JSON document that [`import_tweaks`] reads.
pub fn export_tweaks<'a>(tweaks: impl IntoIterator<Item = &'a Tweak>) -> String {
    let document = Document {
        header: Header {
            format: FORMAT.into(),
            version: VERSION,
        },
        tweaks: tweaks.into_iter().map(SharedTweak::from).collect(),
    };
    // Plain data with text keys: there is nothing in it JSON cannot express.
    serde_json::to_string_pretty(&document).unwrap_or_default()
}

/// Reads a document received from someone else. All or nothing: a file with one invalid tweak
/// was damaged or tampered with, and is refused as a whole.
pub fn import_tweaks(json: &str, ids: &mut IdSequence) -> Result<Vec<ImportedTweak>, ShareError> {
    if json.len() > MAX_DOCUMENT_BYTES {
        return Err(ShareError::TooLarge);
    }
    // Read first and alone, to tell a file from the future apart from a file of another kind.
    let header: Header = serde_json::from_str(json).map_err(|_| ShareError::NotTweaks)?;
    if header.format != FORMAT {
        return Err(ShareError::NotTweaks);
    }
    if header.version > VERSION {
        return Err(ShareError::TooRecent(header.version));
    }
    let document: Document = serde_json::from_str(json).map_err(|_| ShareError::NotTweaks)?;
    match document.tweaks.len() {
        0 => Err(ShareError::Empty),
        count if count > MAX_TWEAKS => Err(ShareError::TooLarge),
        _ => document
            .tweaks
            .into_iter()
            .map(|shared| receive(shared, ids))
            .collect(),
    }
}

fn receive(shared: SharedTweak, ids: &mut IdSequence) -> Result<ImportedTweak, ShareError> {
    let host =
        normalize_host(&shared.host).ok_or_else(|| ShareError::InvalidHost(shared.host.clone()))?;
    if shared.hidden.len() > MAX_HIDDEN {
        return Err(ShareError::TooLarge);
    }
    let hidden = shared
        .hidden
        .iter()
        .map(|raw| {
            safe_selector(raw)
                .map(str::to_owned)
                .ok_or_else(|| ShareError::InvalidSelector(raw.clone()))
        })
        .collect::<Result<_, _>>()?;
    let name = tidy_name(&shared.name);
    let slider = |value: f32| value.clamp(-1.0, 1.0);
    let has_script = !shared.script.trim().is_empty();
    Ok(ImportedTweak {
        loads_remote_files: loads_remote_files(&shared.css),
        withheld_script: has_script.then_some(shared.script),
        tweak: Tweak {
            name: if name.is_empty() { host.clone() } else { name },
            tint: shared.tint,
            saturation: slider(shared.saturation),
            brightness: slider(shared.brightness),
            contrast: slider(shared.contrast),
            invert: shared.invert,
            font: shared.font,
            font_scale: shared.font_scale.clamp(MIN_FONT_SCALE, MAX_FONT_SCALE),
            text_case: shared.text_case,
            hidden,
            css: shared.css,
            ..Tweak::new(ids.allocate(), host)
        },
    })
}

fn tidy_name(name: &str) -> String {
    let visible: String = name.chars().filter(|c| !c.is_control()).collect();
    visible.trim().chars().take(MAX_NAME_CHARS).collect()
}

/// Errs on the side of warning: an escape could hide the word, so any escape counts.
fn loads_remote_files(css: &str) -> bool {
    let css = css.to_ascii_lowercase();
    ["url(", "@import", "image-set(", "\\"]
        .iter()
        .any(|sign| css.contains(sign))
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn full() -> Tweak {
        Tweak {
            name: "Calm evening".into(),
            tint: Some(Rgb::hex(0xff_c2_7a)),
            saturation: -0.5,
            invert: true,
            font: FontChoice::Serif,
            font_scale: 1.2,
            text_case: TextCase::Lowercase,
            hidden: vec![".promo".into()],
            css: "h1 { color: red }".into(),
            ..Tweak::new(TweakId(7), "example.com")
        }
    }

    fn import(json: &str) -> Result<Vec<ImportedTweak>, ShareError> {
        import_tweaks(json, &mut IdSequence::default())
    }

    fn document(tweaks: &str) -> String {
        format!(r#"{{"format":"solstice-tweaks","version":1,"tweaks":[{tweaks}]}}"#)
    }

    #[test]
    fn a_shared_tweak_arrives_as_it_left_with_a_new_identity() {
        let mut ids = IdSequence::default();
        ids.skip_past(40);
        let received = import_tweaks(&export_tweaks([&full()]), &mut ids).unwrap();
        let expected = Tweak {
            id: TweakId(41),
            ..full()
        };
        assert_eq!(received.len(), 1);
        assert_eq!(received[0].tweak, expected);
        assert!(received[0].withheld_script.is_none() && !received[0].loads_remote_files);
    }

    #[test]
    fn a_received_script_does_not_run_until_it_is_trusted() {
        let mut tweak = full();
        tweak.script = "alert(1)".into();
        let received = import(&export_tweaks([&tweak])).unwrap().remove(0);
        assert_eq!(received.tweak.script, "");
        assert_eq!(received.withheld_script.as_deref(), Some("alert(1)"));
        assert_eq!(received.trusting_script().script, "alert(1)");
    }

    #[test]
    fn a_style_that_fetches_files_is_flagged() {
        for css in [
            "a{background:URL(https://spy.test/a.png)}",
            "@import 'https://spy.test/a.css';",
            r"a{background:\75rl(https://spy.test)}",
        ] {
            let mut tweak = full();
            tweak.css = css.into();
            let received = import(&export_tweaks([&tweak])).unwrap();
            assert!(received[0].loads_remote_files, "{css}");
        }
    }

    #[test]
    fn missing_fields_are_neutral_and_numbers_are_clamped() {
        let received = import(&document(
            r#"{"host":"WWW.Example.com","contrast":99,"font_scale":0}"#,
        ));
        let tweak = &received.unwrap()[0].tweak;
        assert_eq!(
            (tweak.host.as_str(), tweak.name.as_str()),
            ("example.com", "example.com")
        );
        assert_eq!((tweak.contrast, tweak.font_scale), (1.0, MIN_FONT_SCALE));
        assert!(tweak.enabled && !tweak.invert);
    }

    #[test]
    fn what_is_not_a_list_of_tweaks_is_refused() {
        for json in [
            "",
            "[]",
            "{}",
            r#"{"format":"other","version":1,"tweaks":[]}"#,
            r#"{"format":"solstice-tweaks","version":1}"#,
            r#"{"format":"solstice-tweaks","version":1,"tweaks":[{"tint":"red"}]}"#,
        ] {
            assert_eq!(import(json), Err(ShareError::NotTweaks), "{json}");
        }
        assert_eq!(import(&document("")), Err(ShareError::Empty));
    }

    #[test]
    fn a_document_from_a_later_version_says_so() {
        let json = r#"{"format":"solstice-tweaks","version":2,"rules":{}}"#;
        assert_eq!(import(json), Err(ShareError::TooRecent(2)));
    }

    #[test]
    fn one_invalid_tweak_refuses_the_whole_document() {
        let bad_host = document(r#"{"host":"example.com"},{"host":"*"}"#);
        assert_eq!(import(&bad_host), Err(ShareError::InvalidHost("*".into())));
        let bad_selector = document(r#"{"host":"example.com","hidden":["a{}"]}"#);
        let error = ShareError::InvalidSelector("a{}".into());
        assert_eq!(import(&bad_selector), Err(error));
    }

    #[test]
    fn an_enormous_document_is_not_even_read() {
        let json = " ".repeat(MAX_DOCUMENT_BYTES + 1);
        assert_eq!(import(&json), Err(ShareError::TooLarge));
        let many = vec![r#"{"host":"example.com"}"#; MAX_TWEAKS + 1].join(",");
        assert_eq!(import(&document(&many)), Err(ShareError::TooLarge));
    }

    proptest! {
        #[test]
        fn numbers_survive_a_round_trip(
            saturation in -1.0_f32..=1.0,
            scale in MIN_FONT_SCALE..=MAX_FONT_SCALE,
            css in any::<String>(),
        ) {
            let tweak = Tweak { saturation, font_scale: scale, css, ..full() };
            let received = import(&export_tweaks([&tweak])).unwrap().remove(0).tweak;
            prop_assert_eq!(Tweak { id: tweak.id, ..received }, tweak);
        }

        #[test]
        fn arbitrary_text_is_refused_without_panicking(text in any::<String>()) {
            prop_assert!(import(&text).is_err());
        }

        #[test]
        fn a_tweak_with_absurd_numbers_can_still_be_shared(value in any::<f32>()) {
            let tweak = Tweak { contrast: value, font_scale: value, ..full() };
            prop_assert!(import(&export_tweaks([&tweak])).is_ok());
        }
    }
}
