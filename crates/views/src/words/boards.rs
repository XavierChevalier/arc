//! Boards, notes and captures.

use super::{Words, words};
use solstice_application::ports::vocabulary::Language;
use solstice_domain::library::DayLabel;

impl Words {
    /// "Edited today at 14:32". The year is told when it is not the current one.
    pub fn edited(self, day: DayLabel, this_year: i32, time: &str) -> String {
        let when = self.day(day, this_year);
        let is_name = matches!(day, DayLabel::Date(..)) && self.language() == Language::English;
        // Days have a capital in English only, and "today" in neither once inside a sentence.
        let when = if is_name {
            when.into_owned()
        } else {
            uncapitalized(&when)
        };
        self.edited_when(&when, time).into_owned()
    }

    pub fn word_count(self, count: usize) -> String {
        match (count, self.language()) {
            // French counts nothing as one.
            (1, _) | (0, Language::French) => self.one_word(count),
            _ => self.many_words(count),
        }
        .into_owned()
    }

    pub fn shapes_on_board(self, count: usize) -> String {
        match count {
            0 => self.no_shape(),
            1 => self.one_shape(),
            _ => self.many_shapes(count),
        }
        .into_owned()
    }
}

fn uncapitalized(words: &str) -> String {
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_lowercase().chain(letters).collect()
    })
}

words! {
    edited_when(day: &str, time: &str) => "Edited {day} at {time}" | "Modifié {day} à {time}";
    one_word(count: usize) => "{count} word" | "{count} mot";
    many_words(count: usize) => "{count} words" | "{count} mots";

    note_form => "How to show the note" | "Affichage de la note";
    note_write => "Write" | "Écrire";
    note_read => "Read" | "Lire";
    note_title => "Title" | "Titre";
    note_text => "Text of the note" | "Texte de la note";
    note_start => "Write something. Markdown works here: # title, - list, - [ ] task."
        | "Écrivez quelque chose. Le Markdown fonctionne ici : # titre, - liste, - [ ] tâche.";
    note_is_blank => "Nothing to read yet" | "Rien à lire pour l’instant";
    note_is_blank_hint => "What you write shows up here, laid out." | "Ce que vous écrivez apparaît ici, mis en forme.";
    copy_note => "Copy the text" | "Copier le texte";
    delete_note => "Delete the note" | "Supprimer la note";

    board_name => "Name of the board" | "Nom du tableau";
    no_shape => "Nothing on it yet" | "Rien dessus pour l’instant";
    one_shape => "1 shape" | "1 forme";
    many_shapes(count: usize) => "{count} shapes" | "{count} formes";
    blank_board => "A blank sheet" | "Une feuille blanche";
    blank_board_hint => "Pick a tool below, double-click to write, or drop pictures here."
        | "Choisissez un outil en bas, double-cliquez pour écrire ou déposez des images ici.";
    about_board => "Paper and more" | "Papier et autres réglages";
    board_paper => "Paper" | "Papier";
    duplicate_board => "Duplicate the board" | "Dupliquer le tableau";
    delete_board => "Delete the board" | "Supprimer le tableau";
    undo => "Undo" | "Annuler la dernière action";
    redo => "Redo" | "Rétablir";
    board_zoom => "Zoom" | "Zoom";
    board_zoom_in => "Zoom in" | "Zoom avant";
    board_zoom_out => "Zoom out" | "Zoom arrière";
    show_whole_board => "Show everything" | "Tout afficher";

    board_tools => "Tools" | "Outils";
    tool_select => "Select" | "Sélection";
    tool_hand => "Move around" | "Se déplacer";
    tool_pen => "Pen" | "Stylo";
    tool_rectangle => "Rectangle" | "Rectangle";
    tool_ellipse => "Ellipse" | "Ellipse";
    tool_arrow => "Arrow" | "Flèche";
    tool_text => "Text" | "Texte";
    add_pictures => "Add pictures" | "Ajouter des images";
    board_text => "Text on the board" | "Texte sur le tableau";

    board_style => "Style" | "Style";
    shape_colour => "Colour" | "Couleur";
    shape_fill => "Fill" | "Remplissage";
    no_fill => "No fill" | "Sans remplissage";
    light_fills => "Light fills" | "Remplissages clairs";
    solid_fills => "Solid fills" | "Remplissages vifs";
    line_width => "Line" | "Trait";
    line_fine => "Fine" | "Fin";
    line_medium => "Medium" | "Moyen";
    line_thick => "Thick" | "Épais";
    line_marker => "Marker" | "Marqueur";
    letter_size => "Size of the text" | "Taille du texte";
    letters_small => "Small" | "Petit";
    letters_medium => "Medium" | "Moyen";
    letters_large => "Large" | "Grand";
    letters_huge => "Huge" | "Très grand";
    shape_order => "Order" | "Ordre";
    to_front => "Bring to front" | "Mettre au premier plan";
    forward => "Bring forward" | "Avancer d’un plan";
    backward => "Send backward" | "Reculer d’un plan";
    to_back => "Send to back" | "Mettre à l’arrière-plan";
    duplicate_shapes => "Duplicate" | "Dupliquer";
    delete_shapes => "Delete" | "Supprimer";
    open_source(site: &str) => "Open the page on {site}" | "Ouvrir la page sur {site}";

    colour_ink => "Ink" | "Encre";
    colour_stone => "Stone" | "Pierre";
    colour_rose => "Rose" | "Rose";
    colour_ember => "Ember" | "Braise";
    colour_dawn => "Dawn" | "Aube";
    colour_leaf => "Leaf" | "Feuille";
    colour_tide => "Tide" | "Marée";
    colour_lake => "Lake" | "Lac";
    colour_dusk => "Dusk" | "Crépuscule";
    colour_frost => "Frost" | "Givre";
    light_colour(name: &str) => "{name}, light" | "{name}, clair";
    paper_white => "White" | "Blanc";
    paper_sand => "Sand" | "Sable";
    paper_mint => "Mint" | "Menthe";
    paper_slate => "Slate" | "Ardoise";
}

#[cfg(test)]
mod tests {
    use super::*;
    use solstice_domain::library::{CivilDate, Weekday};

    #[test]
    fn the_last_change_is_told_in_a_sentence() {
        let date = CivilDate {
            year: 2025,
            month: 10,
            day: 6,
        };
        let monday = DayLabel::Date(date, Weekday::Monday);
        let (english, french) = (Words::new(Language::English), Words::new(Language::French));
        assert_eq!(
            english.edited(DayLabel::Today, 2025, "9:05"),
            "Edited today at 9:05"
        );
        assert_eq!(
            english.edited(monday, 2025, "9:05"),
            "Edited Monday, October 6 at 9:05"
        );
        assert_eq!(
            french.edited(monday, 2025, "9:05"),
            "Modifié lundi 6 octobre à 9:05"
        );
    }

    #[test]
    fn nothing_is_plural_in_english_and_singular_in_french() {
        let (english, french) = (Words::new(Language::English), Words::new(Language::French));
        assert_eq!(english.word_count(0), "0 words");
        assert_eq!(french.word_count(0), "0 mot");
        assert_eq!(french.word_count(2), "2 mots");
    }
}
