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
    open_link(address: &str) => "Open {address}" | "Ouvrir {address}";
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
