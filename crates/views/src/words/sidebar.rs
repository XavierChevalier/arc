//! The sidebar, the editors of spaces and of live folders.

use super::{Words, words};
use std::borrow::Cow;

words! {
    // Navigation.
    sidebar_name => "Sidebar" | "Barre latérale";
    sidebar_width => "Width of the sidebar" | "Largeur de la barre latérale";
    sidebar_hide => "Hide the sidebar" | "Masquer la barre latérale";
    sidebar_keep => "Keep the sidebar open" | "Garder la barre latérale ouverte";
    sidebar_window_minimize => "Minimize" | "Réduire";
    sidebar_window_maximize => "Maximize" | "Agrandir";
    sidebar_window_restore => "Restore" | "Restaurer";
    sidebar_window_close => "Close the window" | "Fermer la fenêtre";
    sidebar_private_window => "Private window" | "Fenêtre privée";
    sidebar_private_window_note =>
        "History, cookies and tabs are forgotten when it closes"
        | "L’historique, les cookies et les onglets sont oubliés à sa fermeture";

    // Address.
    sidebar_address_hint => "Search or go to a site" | "Rechercher ou ouvrir un site";
    sidebar_address_of(address: &str) => "Address: {address}" | "Adresse\u{a0}: {address}";
    sidebar_connection_secure => "Secure connection" | "Connexion sécurisée";
    sidebar_connection_insecure => "Not secure: others may read or change this page"
        | "Non sécurisé\u{a0}: d’autres peuvent lire ou modifier cette page";
    sidebar_connection_broken => "The identity of this site cannot be checked"
        | "L’identité de ce site ne peut pas être vérifiée";
    sidebar_connection_local => "On your computer or your network" | "Sur votre ordinateur ou votre réseau";
    sidebar_connection_internal => "Page of Solstice" | "Page de Solstice";
    sidebar_site_panel_of(state: &str) => "{state}. About this site" | "{state}. À propos de ce site";
    sidebar_tweak_site => "Tweak this site" | "Retoucher ce site";

    // Lists.
    sidebar_favorites => "Favourites" | "Favoris";
    sidebar_favorites_drop => "Drop here to keep it in every space" | "Déposez ici pour le garder partout";
    sidebar_rows_of(space: &str) => "Tabs of {space}" | "Onglets de {space}";
    sidebar_today => "Today" | "Aujourd’hui";
    sidebar_clear => "Clear" | "Ranger";
    sidebar_clear_note => "Archive the tabs of the day" | "Archiver les onglets du jour";
    sidebar_sort_by_site => "Sort by site" | "Trier par site";
    sidebar_new_tab => "New tab" | "Nouvel onglet";
    sidebar_close => "Close" | "Fermer";
    sidebar_put_to_sleep => "Put to sleep" | "Mettre en veille";
    sidebar_mute_tab => "Mute" | "Couper le son";
    sidebar_unmute_tab => "Unmute" | "Rétablir le son";
    sidebar_page_crashed => "This page crashed. Reload it" | "Cette page a planté. L’actualiser";
    sidebar_page_failed => "This page did not load. Try again" | "Cette page ne s’est pas chargée. Réessayer";
    sidebar_return_to(address: &str) => "Return to {address}" | "Revenir à {address}";
    sidebar_rename_field => "New name" | "Nouveau nom";
    sidebar_loading => "Loading" | "Chargement";
    sidebar_asleep => "Asleep" | "En veille";
    /// Read aloud after the titles of the panes.
    sidebar_split_of(first: &str, others: usize) =>
        "{first} and {others} more side by side" | "{first} et {others} de plus côte à côte";

    // Folders.
    sidebar_folder_empty => "Empty" | "Vide";
    feed_refreshing => "Checking for news" | "Recherche de nouveautés";
    feed_never => "Not checked yet" | "Pas encore vérifié";
    feed_checked(when: &str) => "Checked {when}" | "Vérifié {when}";
    feed_problem => "The feed could not be read. Try again"
        | "Le flux n’a pas pu être lu. Réessayer";
    sidebar_just_now => "just now" | "à l’instant";
    sidebar_minutes_ago(count: i64) => "{count} min ago" | "il y a {count} min";
    sidebar_hours_ago(count: i64) => "{count} h ago" | "il y a {count} h";
    sidebar_days_ago(count: i64) => "{count} d ago" | "il y a {count} j";

    // Menus of rows.
    row_pin => "Pin" | "Épingler";
    row_unpin => "Unpin" | "Détacher";
    row_add_favorite => "Add to favourites" | "Ajouter aux favoris";
    row_remove_favorite => "Remove from favourites" | "Retirer des favoris";
    row_move_to_space => "Move to space" | "Déplacer vers l’espace";
    row_in_folder => "Put in a new folder" | "Mettre dans un nouveau dossier";
    row_beside => "Show beside the current tab" | "Afficher à côté de l’onglet actif";
    row_beside_right => "To the right" | "À droite";
    row_beside_below => "Below" | "En dessous";
    row_set_home => "Pin the current address instead" | "Épingler plutôt l’adresse actuelle";
    row_rename => "Rename" | "Renommer";
    row_duplicate => "Duplicate" | "Dupliquer";
    row_close_others => "Close the others" | "Fermer les autres";
    row_close_below => "Close those below" | "Fermer ceux du dessous";
    row_remove => "Remove from the sidebar" | "Retirer de la barre latérale";
    row_split_side_by_side => "Side by side" | "Côte à côte";
    row_split_stacked => "One above the other" | "L’un au-dessus de l’autre";
    row_take_out => "Take out of the split" | "Sortir de la vue partagée";
    row_selected(count: usize) => "{count} selected" | "{count} sélectionnés";
    row_close_selected => "Close them" | "Les fermer";
    row_clear_selection => "Clear the selection" | "Annuler la sélection";

    // Menus of folders and spaces.
    folder_icon => "Icon" | "Icône";
    folder_plain_icon => "Default icon" | "Icône par défaut";
    folder_follow_feed => "Follow a feed…" | "Suivre un flux…";
    folder_edit_feed => "Edit the feed…" | "Modifier le flux…";
    folder_refresh_feed => "Check now" | "Vérifier maintenant";
    folder_stop_feed => "Stop following, keep the tabs" | "Ne plus suivre, garder les onglets";
    folder_unwrap => "Remove the folder, keep its tabs" | "Retirer le dossier, garder ses onglets";
    folder_delete => "Delete the folder and its tabs" | "Supprimer le dossier et ses onglets";
    space_menu(name: &str) => "Options of {name}" | "Options de {name}";

    // What goes on.
    sidebar_now_playing => "Now playing" | "Lecture en cours";
    sidebar_play => "Play" | "Lecture";
    sidebar_pause => "Pause" | "Pause";
    sidebar_go_to_tab(title: &str) => "Go to {title}" | "Aller à {title}";
    sidebar_downloads_going(count: usize) => "{count} downloads" | "{count} téléchargements";
    sidebar_show_player => "Show in a corner" | "Afficher dans un coin";
    sidebar_downloads_open => "Show the downloads" | "Afficher les téléchargements";
    sidebar_download_resume => "Resume" | "Reprendre";
    sidebar_download_cancel => "Cancel the download" | "Annuler le téléchargement";
    sidebar_download_paused => "Paused" | "En pause";
    sidebar_download_left(time: &str) => "{time} left" | "Encore {time}";

    // Horizon.
    sidebar_spaces => "Spaces" | "Espaces";
    sidebar_space_with_profile(space: &str, profile: &str) => "{space}, profile {profile}"
        | "{space}, profil {profile}";
    sidebar_all_spaces => "All spaces" | "Tous les espaces";

    // Editor of spaces.
    space_editor_new => "New space" | "Nouvel espace";
    space_editor_edit => "Edit space" | "Modifier l’espace";
    space_name => "Name" | "Nom";
    space_name_hint => "Work, travel, home…" | "Travail, voyage, maison…";
    space_icon => "Icon" | "Icône";
    space_glyphs => "Drawings" | "Dessins";
    space_emoji => "Emoji" | "Emoji";
    space_emoji_field => "Another emoji" | "Un autre emoji";
    space_emoji_hint => "Type or paste another one" | "Saisissez ou collez-en un autre";
    space_presets => "Skies" | "Ciels";
    space_colors => "Colours" | "Couleurs";
    space_color(rank: usize) => "Colour {rank}" | "Couleur {rank}";
    space_lightness(rank: usize) => "Brightness of colour {rank}"
        | "Luminosité de la couleur {rank}";
    space_add_color => "Add a colour" | "Ajouter une couleur";
    space_remove_color(rank: usize) => "Remove colour {rank}" | "Retirer la couleur {rank}";
    space_intensity => "Strength" | "Force";
    space_grain => "Grain" | "Grain";
    space_angle => "Direction of the light" | "Direction de la lumière";
    space_appearance => "Appearance" | "Apparence";
    space_appearance_auto => "Auto" | "Auto";
    space_appearance_light => "Light" | "Clair";
    space_appearance_dark => "Dark" | "Sombre";
    space_profile => "Profile" | "Profil";
    space_profile_note =>
        "Spaces with the same profile share cookies, passwords and favourites."
        | "Les espaces d’un même profil partagent cookies, mots de passe et favoris.";
    space_new_profile => "New profile…" | "Nouveau profil…";
    space_new_profile_name => "Its name" | "Son nom";
    space_new_profile_hint => "Work, family…" | "Travail, famille…";
    space_create => "Create the space" | "Créer l’espace";
    editor_save => "Save" | "Enregistrer";
    editor_cancel => "Cancel" | "Annuler";

    sky_first_light => "First light" | "Premières lueurs";
    sky_valley_mist => "Valley mist" | "Brume de vallée";
    sky_clear_noon => "Clear noon" | "Plein midi";
    sky_passing_cloud => "Passing cloud" | "Nuage de passage";
    sky_after_rain => "After the rain" | "Après la pluie";
    sky_ripe_field => "Ripe field" | "Blés mûrs";
    sky_low_sun => "Low sun" | "Soleil rasant";
    sky_last_ember => "Last ember" | "Dernière braise";
    sky_slow_dusk => "Slow dusk" | "Lent crépuscule";
    sky_polar_glow => "Polar glow" | "Lueur polaire";
    sky_moonless => "Moonless" | "Nuit sans lune";

    // Editor of live folders.
    feed_editor_new => "New live folder" | "Nouveau dossier vivant";
    feed_editor_edit => "Edit the feed" | "Modifier le flux";
    /// An ordinary folder starts to follow a feed.
    feed_editor_for(folder: &str) => "A feed for {folder}" | "Un flux pour {folder}";
    feed_editor_note =>
        "A live folder keeps the latest entries of a site at hand."
        | "Un dossier vivant garde sous la main les dernières publications d’un site.";
    feed_address => "Address of the site or of its feed" | "Adresse du site ou de son flux";
    feed_address_hint => "example.com/blog" | "exemple.fr/blog";
    feed_checking => "Reading the address…" | "Lecture de l’adresse…";
    feed_found => "This page offers several feeds. Choose one."
        | "Cette page propose plusieurs flux. Choisissez-en un.";
    feed_not_an_address => "This is not an address. Try example.com."
        | "Ce n’est pas une adresse. Essayez exemple.fr.";
    feed_unreachable => "The site did not answer. Check the address or the connection."
        | "Le site n’a pas répondu. Vérifiez l’adresse ou la connexion.";
    feed_not_a_feed => "There is no feed at this address. Try the page that lists the articles."
        | "Aucun flux à cette adresse. Essayez la page qui liste les articles.";
    feed_follow => "Follow" | "Suivre";
}

impl Words {
    /// The name of a sky offered in the editor of spaces, from the identifier the domain gives it.
    pub fn sky(self, id: &str) -> Option<Cow<'static, str>> {
        Some(match id {
            "first-light" => self.sky_first_light(),
            "valley-mist" => self.sky_valley_mist(),
            "clear-noon" => self.sky_clear_noon(),
            "passing-cloud" => self.sky_passing_cloud(),
            "after-rain" => self.sky_after_rain(),
            "ripe-field" => self.sky_ripe_field(),
            "low-sun" => self.sky_low_sun(),
            "last-ember" => self.sky_last_ember(),
            "slow-dusk" => self.sky_slow_dusk(),
            "polar-glow" => self.sky_polar_glow(),
            "moonless" => self.sky_moonless(),
            _ => return None,
        })
    }

    /// How long ago something happened, at the end of a sentence.
    pub fn sidebar_ago(self, millis: i64) -> Cow<'static, str> {
        const MINUTE: i64 = 60_000;
        const HOUR: i64 = 60 * MINUTE;
        const DAY: i64 = 24 * HOUR;
        match millis {
            ..MINUTE => self.sidebar_just_now(),
            MINUTE..HOUR => self.sidebar_minutes_ago(millis / MINUTE),
            HOUR..DAY => self.sidebar_hours_ago(millis / HOUR),
            DAY.. => self.sidebar_days_ago(millis / DAY),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use solstice_application::ports::vocabulary::Language;
    use solstice_domain::theme::PRESETS;

    #[test]
    fn every_sky_of_the_domain_has_a_name() {
        for language in [Language::English, Language::French] {
            for preset in &PRESETS {
                let name = Words::new(language).sky(preset.id);
                assert!(name.is_some(), "{}", preset.id);
            }
        }
    }

    #[test]
    fn moments_are_told_with_the_largest_unit_that_fits() {
        let words = Words::new(Language::English);
        assert_eq!(words.sidebar_ago(59_999), "just now");
        assert_eq!(words.sidebar_ago(60_000), "1 min ago");
        assert_eq!(words.sidebar_ago(7_200_000), "2 h ago");
        assert_eq!(words.sidebar_ago(259_200_000), "3 d ago");
    }
}
