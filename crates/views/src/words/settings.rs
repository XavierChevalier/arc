//! The settings page.

mod about;
mod links;
mod privacy;
mod search;
mod shortcuts;
mod spaces;

use super::{Words, words};
use solstice_domain::workspace::ArchiveAfter;
use std::borrow::Cow;

impl Words {
    /// "After 2 hours", for a delay in minutes.
    pub fn after_minutes(self, minutes: u32) -> Cow<'static, str> {
        match (minutes / 60, minutes % 60) {
            (1, 0) => self.settings_after_hour(),
            (24, 0) => self.settings_after_day(),
            (hours, 0) => self.settings_after_hours(hours),
            _ => self.settings_after_minutes(minutes),
        }
    }

    pub fn archive_after(self, delay: ArchiveAfter) -> Cow<'static, str> {
        match delay {
            ArchiveAfter::TwelveHours => self.settings_after_hours(12),
            ArchiveAfter::OneDay => self.settings_after_day(),
            ArchiveAfter::SevenDays => self.settings_after_days(7),
            ArchiveAfter::ThirtyDays => self.settings_after_days(30),
            ArchiveAfter::Never => self.settings_never(),
        }
    }
}

words! {
    settings_sections => "Sections of the settings" | "Rubriques des réglages";
    settings_general => "General" | "Général";
    settings_appearance => "Appearance" | "Apparence";
    settings_spaces => "Spaces and profiles" | "Espaces et profils";
    settings_search => "Search" | "Recherche";
    settings_links => "Links" | "Liens";
    settings_shortcuts => "Shortcuts" | "Raccourcis";
    settings_privacy => "Privacy" | "Confidentialité";
    settings_passwords => "Passwords" | "Mots de passe";
    settings_downloads => "Downloads" | "Téléchargements";
    settings_import => "Import and export" | "Importer, exporter";
    settings_about => "About" | "À propos";
}

// Buttons of several sections.
words! {
    settings_add => "Add" | "Ajouter";
    settings_save => "Save" | "Enregistrer";
    settings_cancel => "Cancel" | "Annuler";
    settings_edit(name: &str) => "Edit {name}" | "Modifier {name}";
    settings_remove => "Remove" | "Supprimer";
    settings_more_about(name: &str) => "More about {name}" | "Autres actions pour {name}";
    settings_move_up => "Move up" | "Monter";
    settings_move_down => "Move down" | "Descendre";
}

// Delays.
words! {
    settings_after_minutes(count: u32) => "After {count} minutes" | "Après {count} minutes";
    settings_after_hour => "After 1 hour" | "Après 1 heure";
    settings_after_hours(count: u32) => "After {count} hours" | "Après {count} heures";
    settings_after_day => "After 1 day" | "Après 1 jour";
    settings_after_days(count: u32) => "After {count} days" | "Après {count} jours";
    settings_never => "Never" | "Jamais";
}

// General.
words! {
    settings_is_default => "Solstice is your default browser" | "Solstice est votre navigateur par défaut";
    settings_is_default_hint =>
        "The links you click in other applications open here."
        | "Les liens cliqués dans vos autres applications s’ouvrent ici.";
    settings_not_default => "Solstice is not your default browser" | "Solstice n’est pas votre navigateur par défaut";
    settings_not_default_hint =>
        "The links you click in other applications open somewhere else."
        | "Les liens cliqués dans vos autres applications s’ouvrent ailleurs.";
    settings_unknown_default => "Default browser" | "Navigateur par défaut";
    settings_unknown_default_hint =>
        "Your system does not say which browser opens your links."
        | "Votre système n’indique pas quel navigateur ouvre vos liens.";
    settings_make_default => "Make it the default" | "Définir par défaut";

    settings_language_and_start => "Language and start" | "Langue et démarrage";
    settings_language => "Language" | "Langue";
    settings_language_hint =>
        "For the interface of Solstice. Sites keep their own."
        | "Celle de l’interface de Solstice. Les sites gardent la leur.";
    settings_language_system => "Same as the system" | "Celle du système";
    /// Each language goes by its own name, so that one can come back from the other.
    settings_language_english => "English" | "English";
    settings_language_french => "Français" | "Français";
    settings_restore => "Pick up where you left off" | "Reprendre là où vous en étiez";
    settings_restore_hint =>
        "Opens your windows again with the pages they showed. Either way, your tabs stay in the sidebar."
        | "Rouvre vos fenêtres avec les pages qu’elles montraient. Dans tous les cas, vos onglets restent dans la barre latérale.";

    settings_tabs_and_pages => "Tabs and pages" | "Onglets et pages";
    settings_archive => "Put unused tabs away" | "Ranger les onglets inutilisés";
    settings_archive_hint =>
        "Tabs of the day go to the archive after this long without use. Pinned ones stay."
        | "Passé ce délai, les onglets du jour rejoignent les archives. Les onglets épinglés restent.";
    settings_archive_hint_in(profile: &str) =>
        "In the profile {profile}, tabs of the day go to the archive after this long without use. Pinned ones stay."
        | "Dans le profil {profile}, les onglets du jour rejoignent les archives passé ce délai. Les onglets épinglés restent.";
    settings_discard => "Save memory" | "Économiser la mémoire";
    settings_discard_hint =>
        "Unloads the pages you have not looked at for this long. They load again when you come back."
        | "Décharge les pages que vous n’avez pas regardées depuis ce délai. Elles se rechargent à votre retour.";
    settings_mini_player => "Keep videos in sight" | "Garder les vidéos sous les yeux";
    settings_mini_player_hint =>
        "When you leave the tab of a video that plays, it floats in a corner."
        | "Quand vous quittez l’onglet d’une vidéo en lecture, elle flotte dans un coin.";
}

// Appearance.
words! {
    settings_light => "Light" | "Lumière";
    settings_light_hint =>
        "A space can decide for itself: edit it to change its sky."
        | "Un espace peut décider pour lui-même : modifiez-le pour changer son ciel.";
    settings_light_auto => "Same as the system" | "Celle du système";
    settings_light_day => "Light" | "Claire";
    settings_light_night => "Dark" | "Sombre";
    settings_window => "Window" | "Fenêtre";
    settings_side => "Sidebar" | "Barre latérale";
    settings_side_left => "On the left" | "À gauche";
    settings_side_right => "On the right" | "À droite";
    settings_toolbar => "Show the toolbar" | "Afficher la barre d’outils";
    settings_toolbar_hint =>
        "Keeps the whole address above the page."
        | "Garde l’adresse complète au-dessus de la page.";
    settings_tidy_titles => "Shorten the titles of tabs" | "Raccourcir les titres des onglets";
    settings_tidy_titles_hint =>
        "Leaves out the name of the site, which its icon already tells."
        | "Retire le nom du site, que son icône indique déjà.";
    settings_motion => "Motion" | "Mouvement";
    settings_reduce_motion => "Reduce motion" | "Réduire les animations";
    settings_reduce_motion_hint =>
        "Things appear in their place instead of sliding there."
        | "Les éléments apparaissent à leur place au lieu d’y glisser.";
    settings_motion_reduced_by_system =>
        "Your system already asks for it."
        | "Votre système le demande déjà.";
}

// Downloads.
words! {
    settings_files => "Files" | "Fichiers";
    settings_download_folder => "Save files in" | "Enregistrer les fichiers dans";
    settings_change_folder => "Change…" | "Changer…";
    settings_usual_folder => "Back to the usual folder" | "Revenir au dossier habituel";
    settings_ask_where => "Ask where to save each file" | "Demander où enregistrer chaque fichier";
    settings_ask_where_hint =>
        "Otherwise files go straight to the folder above."
        | "Sinon, les fichiers vont directement dans le dossier ci-dessus.";
    settings_see_downloads => "See your downloads" | "Voir vos téléchargements";
}
