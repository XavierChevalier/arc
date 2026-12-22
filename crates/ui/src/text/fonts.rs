use super::cache::{Request, TextEngine};
use crate::style::Type;
use cosmic_text::{FontSystem, fontdb};
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

const SANS: &[u8] = include_bytes!("../../../../assets/fonts/Geist-Variable.ttf");
const MONO: &[u8] = include_bytes!("../../../../assets/fonts/GeistMono-Regular.ttf");

pub(crate) const SANS_FAMILY: &str = "Geist";
pub(crate) const MONO_FAMILY: &str = "Geist Mono";

/// The fonts and the shaped texts, shared by every window and by the renderer.
///
/// Cloning gives another handle to the same fonts. The renderer must use the same fonts as the
/// toolkit, since a glyph refers to its font by an identifier of this collection.
#[derive(Clone)]
pub struct Fonts(Arc<Mutex<TextEngine>>);

impl Fonts {
    /// The built-in fonts only: the same result on every machine. Meant for tests.
    pub fn embedded() -> Self {
        Self::from_database("en-US".into(), database())
    }

    /// The built-in fonts, completed by those of the system for other scripts and emoji.
    /// Reads the font folders, so call it once and share the result.
    pub fn with_system(locale: impl Into<String>) -> Self {
        let mut database = database();
        database.load_system_fonts();
        Self::from_database(locale.into(), database)
    }

    fn from_database(locale: String, database: fontdb::Database) -> Self {
        let system = FontSystem::new_with_locale_and_db(locale, database);
        Self(Arc::new(Mutex::new(TextEngine::new(system))))
    }

    /// Whether a font has a drawing for everything in this text. What is missing shows as boxes.
    pub fn can_draw(&self, text: &str) -> bool {
        let request = Request::new(text, &Type::default(), &[]);
        let paragraph = self.lock().natural(&request);
        let mut glyphs = paragraph.lines.iter().flat_map(|line| &line.glyphs);
        glyphs.all(|glyph| glyph.glyph_id != 0)
    }

    /// Gives the renderer access to the fonts, to draw the glyphs of a scene.
    pub fn with_font_system<R>(&self, body: impl FnOnce(&mut FontSystem) -> R) -> R {
        body(self.lock().font_system())
    }

    pub(crate) fn lock(&self) -> MutexGuard<'_, TextEngine> {
        // A panic while shaping leaves at worst a text out of the cache.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl fmt::Debug for Fonts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Fonts").finish_non_exhaustive()
    }
}

fn database() -> fontdb::Database {
    let mut database = fontdb::Database::new();
    for data in [SANS, MONO] {
        database.load_font_source(fontdb::Source::Binary(Arc::new(data)));
    }
    database.set_sans_serif_family(SANS_FAMILY);
    database.set_monospace_family(MONO_FAMILY);
    database
}

#[cfg(test)]
mod tests {
    use super::*;

    fn font_of(fonts: &Fonts, text: &str) -> fontdb::ID {
        let paragraph = fonts
            .lock()
            .natural(&Request::new(text, &Type::default(), &[]));
        paragraph.lines[0].glyphs[0].font_id
    }

    #[test]
    fn the_fonts_of_the_system_only_fill_the_gaps() {
        let fonts = Fonts::with_system("en-US");
        let interface = font_of(&fonts, "Interface");
        let name = fonts.with_font_system(|system| {
            let face = system.db().face(interface).unwrap();
            face.families[0].0.clone()
        });
        assert_eq!(name, SANS_FAMILY);

        let has_emoji = fonts.with_font_system(|system| {
            let mut faces = system.db().faces();
            faces.any(|face| face.families[0].0.contains("Emoji"))
        });
        // Nothing to fall back to on a machine without such a font.
        if has_emoji {
            assert_ne!(font_of(&fonts, "\u{1f33b}"), interface);
        }
    }

    #[test]
    fn what_no_font_can_draw_is_known() {
        let fonts = Fonts::embedded();
        assert!(fonts.can_draw("Été à Lisbonne"));
        assert!(!fonts.can_draw("\u{1f33b}"));
        assert!(!fonts.can_draw("Sun \u{1f33b}"));
    }

    #[test]
    fn handles_share_the_same_fonts_and_texts() {
        let fonts = Fonts::embedded();
        font_of(&fonts, "Shared");
        let other = fonts.clone();
        font_of(&other, "Shared");
        assert_eq!(other.lock().work().shaped, 1);
    }
}
