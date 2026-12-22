//! Which font draws what the interface font lacks.

use cosmic_text::{Fallback, PlatformFallback};
use unicode_script::Script;

/// Those of the platform, after the pictures in colours: many fonts of letters also have a face or
/// a heart, small and black.
pub(super) struct PicturesFirst(Vec<&'static str>);

const PICTURES: [&str; 2] = ["Apple Color Emoji", "Noto Color Emoji"];

impl PicturesFirst {
    pub(super) fn new() -> Self {
        let others = PlatformFallback.common_fallback();
        Self(PICTURES.iter().chain(others).copied().collect())
    }
}

impl Fallback for PicturesFirst {
    fn common_fallback(&self) -> &[&'static str] {
        &self.0
    }

    fn forbidden_fallback(&self) -> &[&'static str] {
        PlatformFallback.forbidden_fallback()
    }

    fn script_fallback(&self, script: Script, locale: &str) -> &[&'static str] {
        PlatformFallback.script_fallback(script, locale)
    }
}
