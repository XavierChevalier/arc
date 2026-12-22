//! What the icons of spaces and folders show, for those who hear them and for tooltips.

use super::Words;
use solstice_application::ports::vocabulary::Language;

const NAMES: [(&str, &str, &str); 39] = [
    ("sun", "Sun", "Soleil"),
    ("moon", "Moon", "Lune"),
    ("cloud", "Cloud", "Nuage"),
    ("mountain", "Mountain", "Montagne"),
    ("wave", "Waves", "Vagues"),
    ("leaf", "Leaf", "Feuille"),
    ("sparkle", "Sparkle", "Étincelle"),
    ("bolt", "Lightning", "Éclair"),
    ("home", "House", "Maison"),
    ("heart", "Heart", "Cœur"),
    ("star", "Star", "Étoile"),
    ("coffee", "Cup", "Tasse"),
    ("basket", "Basket", "Panier"),
    ("plane", "Plane", "Avion"),
    ("map-pin", "Place", "Lieu"),
    ("globe", "Globe", "Globe"),
    ("briefcase", "Briefcase", "Mallette"),
    ("book", "Book", "Livre"),
    ("bookmark", "Bookmark", "Marque-page"),
    ("note", "Note", "Note"),
    ("pen", "Pen", "Plume"),
    ("code", "Code", "Code"),
    ("flask", "Flask", "Fiole"),
    ("puzzle", "Puzzle", "Puzzle"),
    ("music", "Music", "Musique"),
    ("video", "Film", "Film"),
    ("camera", "Camera", "Appareil photo"),
    ("picture", "Picture", "Image"),
    ("palette", "Palette", "Palette"),
    ("brush", "Brush", "Pinceau"),
    ("bell", "Bell", "Cloche"),
    ("calendar", "Calendar", "Calendrier"),
    ("clock", "Clock", "Horloge"),
    ("flag", "Flag", "Drapeau"),
    ("tag", "Label", "Étiquette"),
    ("target", "Target", "Cible"),
    ("key", "Key", "Clé"),
    ("user", "Person", "Personne"),
    ("users", "People", "Groupe"),
];

impl Words {
    /// The name of an icon of our own set, `None` for an emoji.
    pub fn glyph(self, icon: &str) -> Option<&'static str> {
        let (_, english, french) = NAMES.iter().find(|(name, ..)| *name == icon)?;
        Some(match self.language() {
            Language::English => english,
            Language::French => french,
        })
    }
}
