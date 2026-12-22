//! Per-site restyling written by the user, compiled to CSS and JavaScript.

mod compile;
mod host;
mod selector;
mod share;
mod sheet;
mod tint;

pub use compile::{CompiledTweak, MAX_FONT_SCALE, MIN_FONT_SCALE, compile, compile_all};
pub use host::{in_merge_order, matching, normalize_host};
pub use selector::safe_selector;
pub use share::{ImportedTweak, ShareError, export_tweaks, import_tweaks};

use crate::ids::TweakId;
use crate::theme::Rgb;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FontChoice {
    #[default]
    Default,
    Sans,
    Serif,
    Mono,
    Rounded,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TextCase {
    #[default]
    Default,
    Uppercase,
    Lowercase,
    Capitalize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tweak {
    pub id: TweakId,
    pub name: String,
    /// Host the tweak applies to, sub-domains included.
    pub host: String,
    pub enabled: bool,
    pub tint: Option<Rgb>,
    /// -1 (washed out) to 1 (vivid).
    pub saturation: f32,
    /// -1 (darker) to 1 (brighter).
    pub brightness: f32,
    pub contrast: f32,
    pub invert: bool,
    pub font: FontChoice,
    /// 1 leaves the size untouched.
    pub font_scale: f32,
    pub text_case: TextCase,
    /// CSS selectors of the elements the user hid.
    pub hidden: Vec<String>,
    pub css: String,
    pub script: String,
}

impl Tweak {
    /// A tweak that changes nothing yet.
    pub fn new(id: TweakId, host: impl Into<String>) -> Self {
        let host = host.into();
        Self {
            id,
            name: host.clone(),
            host,
            enabled: true,
            tint: None,
            saturation: 0.0,
            brightness: 0.0,
            contrast: 0.0,
            invert: false,
            font: FontChoice::default(),
            font_scale: 1.0,
            text_case: TextCase::default(),
            hidden: Vec::new(),
            css: String::new(),
            script: String::new(),
        }
    }
}
