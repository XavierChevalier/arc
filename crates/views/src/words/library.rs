//! Archive, history and downloads.

use super::{Words, words};
use solstice_application::ports::vocabulary::Language;
use solstice_domain::library::{CivilDate, DayLabel, UnitLanguage, Weekday};
use std::borrow::Cow;

impl Words {
    /// The heading of a day. The year is told when it is not the current one.
    pub fn day(self, day: DayLabel, this_year: i32) -> Cow<'static, str> {
        let (date, weekday) = match day {
            DayLabel::Today => return self.day_today(),
            DayLabel::Yesterday => return self.day_yesterday(),
            DayLabel::Date(date, weekday) => (date, weekday),
        };
        let date = self.date(date, this_year);
        match self.language() {
            Language::English => format!("{}, {date}", weekday_name(self, weekday)),
            Language::French => format!("{} {date}", weekday_name(self, weekday)),
        }
        .into()
    }

    /// "October 6" or "6 octobre", and the year when it is not the current one.
    pub fn date(self, date: CivilDate, this_year: i32) -> String {
        if date.year != this_year {
            return self.full_date(date);
        }
        let CivilDate { month, day, .. } = date;
        let month = self.month(month);
        match self.language() {
            Language::English => format!("{month} {day}"),
            Language::French if day == 1 => format!("1er {month}"),
            Language::French => format!("{day} {month}"),
        }
    }

    /// "October 6, 2025" or "6 octobre 2025".
    pub fn full_date(self, date: CivilDate) -> String {
        let year = date.year;
        let day = self.date(date, year);
        match self.language() {
            Language::English => format!("{day}, {year}"),
            Language::French => format!("{day} {year}"),
        }
    }

    fn month(self, month: u8) -> &'static str {
        const ENGLISH: [&str; 12] = [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ];
        const FRENCH: [&str; 12] = [
            "janvier",
            "février",
            "mars",
            "avril",
            "mai",
            "juin",
            "juillet",
            "août",
            "septembre",
            "octobre",
            "novembre",
            "décembre",
        ];
        let names = match self.language() {
            Language::English => ENGLISH,
            Language::French => FRENCH,
        };
        names[usize::from(month.clamp(1, 12)) - 1]
    }

    pub(crate) const fn units(self) -> UnitLanguage {
        match self.language() {
            Language::English => UnitLanguage::English,
            Language::French => UnitLanguage::French,
        }
    }
}

fn weekday_name(words: Words, day: Weekday) -> Cow<'static, str> {
    match day {
        Weekday::Monday => words.monday(),
        Weekday::Tuesday => words.tuesday(),
        Weekday::Wednesday => words.wednesday(),
        Weekday::Thursday => words.thursday(),
        Weekday::Friday => words.friday(),
        Weekday::Saturday => words.saturday(),
        Weekday::Sunday => words.sunday(),
    }
}

words! {
    day_today => "Today" | "Aujourd’hui";
    day_yesterday => "Yesterday" | "Hier";
    monday => "Monday" | "Lundi";
    tuesday => "Tuesday" | "Mardi";
    wednesday => "Wednesday" | "Mercredi";
    thursday => "Thursday" | "Jeudi";
    friday => "Friday" | "Vendredi";
    saturday => "Saturday" | "Samedi";
    sunday => "Sunday" | "Dimanche";

    library_sections => "Sections of the library" | "Rubriques de la bibliothèque";
    library_archive => "Archive" | "Archives";
    library_history => "History" | "Historique";
    library_downloads => "Downloads" | "Téléchargements";
    library_boards => "Boards" | "Tableaux";
    library_notes => "Notes" | "Notes";
    library_tweaks => "Tweaks" | "Retouches";

    clear_library_search => "Clear the search" | "Effacer la recherche";
    library_nothing_found => "Nothing found" | "Aucun résultat";
    library_try_fewer_words => "Try fewer words, or other ones." | "Essayez avec moins de mots, ou d’autres.";

    search_archive => "Search the archive" | "Rechercher dans les archives";
    clear_archive => "Empty the archive…" | "Vider les archives…";
    archive_is_empty => "Nothing in the archive yet" | "Rien dans les archives pour l’instant";
    archive_explained =>
        "Tabs you close rest here, and so do those you have not used for a while. You can bring them back any time."
        | "Les onglets que vous fermez viennent se reposer ici, comme ceux que vous n’utilisez plus. Vous pouvez les rouvrir à tout moment.";
    bring_back(title: &str) => "Bring back {title}" | "Rouvrir {title}";
    bring_tab_back => "Bring back" | "Rouvrir";
    forget_tab => "Remove from the archive" | "Retirer des archives";
    /// The space of an archived tab was deleted.
    space_gone => "Deleted space" | "Espace supprimé";
    put_away_unused => "Put away after a while without use" | "Rangé après un moment sans utilisation";

    search_history => "Search the history" | "Rechercher dans l’historique";
    clear_history_button => "Clear" | "Effacer";
    history_is_empty => "No history yet" | "Pas encore d’historique";
    history_explained =>
        "The pages you visit are listed here, on this computer only. Private windows leave no trace."
        | "Les pages que vous visitez s’affichent ici, sur cet ordinateur seulement. Les fenêtres privées ne laissent pas de trace.";
    loading_history => "Loading the history" | "Chargement de l’historique";
    forget_page => "Remove from the history" | "Retirer de l’historique";
    more_about(title: &str) => "More about {title}" | "Autres actions pour {title}";
    open_entry_behind => "Open in the background" | "Ouvrir en arrière-plan";
    all_from(host: &str) => "Everything from {host}" | "Tout ce qui vient de {host}";
    forget_site(host: &str) => "Forget {host}" | "Oublier {host}";
    clear_history_of => "Clear the history of" | "Effacer l’historique";
    last_hour => "The last hour" | "De la dernière heure";
    last_day => "The last 24 hours" | "Des dernières 24 heures";
    last_week => "The last 7 days" | "Des 7 derniers jours";
    last_month => "The last 30 days" | "Des 30 derniers jours";
    all_time => "All time" | "Depuis le début";
    clear_everything => "All time, with cookies and cache…" | "Depuis le début, avec les cookies et le cache…";

    clear_downloads => "Clear the list" | "Effacer la liste";
    no_downloads => "No downloads yet" | "Aucun téléchargement pour l’instant";
    downloads_explained =>
        "The files you download are listed here, with the site they come from."
        | "Les fichiers que vous téléchargez s’affichent ici, avec le site d’où ils viennent.";
    downloaded_of(received: &str, total: &str) => "{received} of {total}" | "{received} sur {total}";
    download_time_left(duration: &str) => "{duration} left" | "encore {duration}";
    download_paused => "Paused" | "En pause";
    download_cancelled => "Cancelled" | "Annulé";
    download_interrupted => "Interrupted before the end" | "Interrompu avant la fin";
    can_run_code => "Can run code" | "Peut exécuter du code";
    open_downloaded(name: &str) => "Open {name}" | "Ouvrir {name}";
    progress_of(name: &str) => "Progress of {name}" | "Progression de {name}";
    pause_download => "Pause" | "Mettre en pause";
    resume_download => "Resume" | "Reprendre";
    cancel_download => "Cancel the download" | "Annuler le téléchargement";
    retry_download => "Download again" | "Télécharger à nouveau";
    reveal_file => "Show in its folder" | "Afficher dans son dossier";
    remove_download => "Remove from the list" | "Retirer de la liste";
    /// Under the name of the section, for assistive technologies.
    downloads_running(count: usize) => "{count} in progress" | "{count} en cours";
}

#[cfg(test)]
mod tests {
    use super::*;

    const MONDAY: DayLabel = DayLabel::Date(
        CivilDate {
            year: 2025,
            month: 10,
            day: 6,
        },
        Weekday::Monday,
    );

    #[test]
    fn a_day_reads_as_people_say_it() {
        let (english, french) = (Words::new(Language::English), Words::new(Language::French));
        assert_eq!(english.day(MONDAY, 2025), "Monday, October 6");
        assert_eq!(french.day(MONDAY, 2025), "Lundi 6 octobre");
        assert_eq!(french.day(DayLabel::Yesterday, 2025), "Hier");
    }

    #[test]
    fn the_year_is_told_when_it_is_another_one() {
        let (english, french) = (Words::new(Language::English), Words::new(Language::French));
        assert_eq!(english.day(MONDAY, 2026), "Monday, October 6, 2025");
        assert_eq!(french.day(MONDAY, 2026), "Lundi 6 octobre 2025");
    }

    #[test]
    fn the_first_of_a_month_is_an_ordinal_in_french() {
        let date = CivilDate {
            year: 2025,
            month: 5,
            day: 1,
        };
        assert_eq!(Words::new(Language::French).date(date, 2025), "1er mai");
    }
}
