//! Keys and the actions they run.

use crate::words::{Words, words};
use solstice_domain::shortcuts::Category;
use std::borrow::Cow;

impl Words {
    pub fn category(self, category: Category) -> Cow<'static, str> {
        match category {
            Category::Tabs => self.settings_keys_tabs(),
            Category::Spaces => self.settings_keys_spaces(),
            Category::Splits => self.settings_keys_splits(),
            Category::Page => self.settings_keys_page(),
            Category::View => self.settings_keys_view(),
            Category::Windows => self.settings_keys_windows(),
            Category::Library => self.settings_keys_library(),
            Category::Tweaks => self.settings_keys_tweaks(),
            Category::Application => self.settings_keys_application(),
        }
    }
}

words! {
    settings_keys_tabs => "Tabs" | "Onglets";
    settings_keys_spaces => "Spaces and folders" | "Espaces et dossiers";
    settings_keys_splits => "Splits" | "Volets";
    settings_keys_page => "Page" | "Page";
    settings_keys_view => "Display" | "Affichage";
    settings_keys_windows => "Windows" | "Fenêtres";
    settings_keys_library => "Library" | "Bibliothèque";
    settings_keys_tweaks => "Tweaks" | "Retouches";
    settings_keys_application => "Solstice" | "Solstice";

    settings_search_keys => "Search a name or keys" | "Rechercher un nom ou des touches";
    settings_reset_keys => "Reset all" | "Tout rétablir";
    settings_no_keys_found => "No shortcut found" | "Aucun raccourci trouvé";
    settings_no_keys_found_hint =>
        "Try the name of an action, or keys such as Ctrl+T."
        | "Essayez le nom d’une action, ou des touches comme Ctrl+T.";

    settings_no_keys => "No keys" | "Aucune touche";
    settings_change_keys(action: &str) => "Change the keys of “{action}”" | "Changer les touches de « {action} »";
    settings_change_keys_short => "Change the keys" | "Changer les touches";
    settings_remove_keys => "Remove the keys" | "Retirer les touches";
    settings_reset_one => "Back to the usual keys" | "Rétablir les touches habituelles";
    settings_press_keys => "Press the new keys" | "Appuyez sur les nouvelles touches";
    settings_keys_to_cancel => "Escape to cancel" | "Échap pour annuler";
    settings_keys_reserved(keys: &str) =>
        "{keys} is already used by pages or by your system. Try other keys."
        | "{keys} sert déjà aux pages ou à votre système. Essayez d’autres touches.";
    settings_keys_taken(keys: &str, action: &str) =>
        "{keys} already does “{action}”."
        | "{keys} sert déjà à « {action} ».";
    settings_keys_take => "Use here instead" | "Utiliser plutôt ici";
    settings_keys_lost(keys: &str, action: &str) =>
        "{keys} now does “{action}”."
        | "{keys} sert maintenant à « {action} ».";
    settings_keys_unreadable =>
        "Your choice could not be used. Here are the usual keys."
        | "Votre choix est inutilisable. Voici les touches habituelles.";
}
