//! Switcher, mini player, panel about a site, confirmations.

use super::{Words, words};
use solstice_domain::permissions::PermissionKind;
use std::borrow::Cow;

impl Words {
    /// The name of a permission, for a list.
    pub fn permission_name(self, permission: PermissionKind) -> Cow<'static, str> {
        match permission {
            PermissionKind::Camera => self.site_camera(),
            PermissionKind::Microphone => self.site_microphone(),
            PermissionKind::ScreenCapture => self.site_screen(),
            PermissionKind::Geolocation => self.site_location(),
            PermissionKind::Notifications => self.site_notifications(),
            PermissionKind::ClipboardRead => self.site_clipboard(),
            PermissionKind::MidiSysex => self.site_midi(),
            PermissionKind::PointerLock => self.site_pointer(),
            PermissionKind::KeyboardLock => self.site_keyboard(),
            PermissionKind::IdleDetection => self.site_idle(),
            PermissionKind::StorageAccess => self.site_storage(),
            PermissionKind::LocalFonts => self.site_fonts(),
            PermissionKind::WindowManagement => self.site_windows(),
            PermissionKind::ProtectedMedia => self.site_protected_media(),
            PermissionKind::MultipleDownloads => self.site_downloads(),
            PermissionKind::OpenExternalApp => self.site_applications(),
        }
    }
}

words! {
    site_camera => "Camera" | "Caméra";
    site_microphone => "Microphone" | "Micro";
    site_screen => "Screen" | "Écran";
    site_location => "Location" | "Position";
    site_notifications => "Notifications" | "Notifications";
    site_clipboard => "Clipboard" | "Presse-papiers";
    site_midi => "Music devices" | "Appareils de musique";
    site_pointer => "Pointer" | "Pointeur";
    site_keyboard => "Whole keyboard" | "Clavier entier";
    site_idle => "Your absences" | "Vos absences";
    site_storage => "Cookies in other sites" | "Cookies sur d’autres sites";
    site_fonts => "Fonts" | "Polices";
    site_windows => "Placing windows" | "Placement des fenêtres";
    site_protected_media => "Protected media" | "Contenus protégés";
    site_downloads => "Several downloads" | "Téléchargements multiples";
    site_applications => "Other applications" | "Autres applications";
}

words! {
    // Panel about the site.
    site_panel(site: &str) => "About {site}" | "À propos de {site}";
    site_secure => "Private connection" | "Connexion privée";
    site_secure_hint => "What you exchange cannot be read on the way, and the certificate is valid." | "Vos échanges ne peuvent pas être lus en chemin, et le certificat est valide.";
    site_insecure => "Exposed connection" | "Connexion exposée";
    site_insecure_hint => "What you type can be read on the way. Keep passwords and card numbers for yourself." | "Ce que vous saisissez peut être lu en chemin. Gardez pour vous mots de passe et numéros de carte.";
    site_broken => "Certificate refused" | "Certificat refusé";
    site_broken_hint => "You opened this page anyway. Someone could be posing as the site." | "Vous avez ouvert cette page malgré tout. Quelqu’un pourrait se faire passer pour le site.";
    site_local => "On your computer or your network" | "Sur votre ordinateur ou votre réseau";
    site_local_hint => "This page does not come from the internet." | "Cette page ne vient pas d’internet.";
    site_internal => "A page of Solstice" | "Une page de Solstice";
    site_internal_hint => "It is part of the browser." | "Elle fait partie du navigateur.";

    site_protection => "Block trackers" | "Bloquer les pisteurs";
    site_nothing_blocked => "Nothing blocked on this page" | "Rien de bloqué sur cette page";
    site_blocked_one => "1 request blocked on this page" | "1 requête bloquée sur cette page";
    site_blocked(count: u32) => "{count} requests blocked on this page" | "{count} requêtes bloquées sur cette page";
    site_protection_off => "Off for this site" | "Désactivé pour ce site";
    site_protection_off_everywhere => "Off in the settings" | "Désactivé dans les réglages";

    site_permissions => "Permissions" | "Autorisations";
    site_no_permission => "This site has not been given any answer." | "Vous n’avez donné aucune réponse à ce site.";
    site_ask => "Ask" | "Demander";
    site_allow => "Allow" | "Autoriser";
    site_deny => "Refuse" | "Refuser";
    site_reset_permissions => "Forget these answers" | "Oublier ces réponses";
    site_every_answer => "Answers to every site" | "Réponses à tous les sites";

    site_copy_address => "Copy address" | "Copier l’adresse";
    site_tweak => "Tweak this site" | "Retoucher ce site";
    site_clear_data => "Clear data of this site" | "Effacer les données de ce site";
}

words! {
    // Switcher.
    switcher_title => "Recent tabs" | "Onglets récents";

    // Mini player.
    player_named(title: &str) => "Mini player: {title}" | "Mini-lecteur\u{a0}: {title}";
    player_play => "Play" | "Lecture";
    player_pause => "Pause" | "Pause";
    player_return => "Back to the tab" | "Revenir à l’onglet";
    player_close => "Close the mini player" | "Fermer le mini-lecteur";
    player_resize => "Size of the mini player" | "Taille du mini-lecteur";
}

words! {
    // Confirmations.
    confirm_cancel => "Cancel" | "Annuler";
    confirm_delete_space(name: &str) => "Delete the space {name}?" | "Supprimer l’espace {name}\u{a0}?";
    confirm_delete_space_empty => "It has no tab left. This cannot be undone." | "Il ne contient plus aucun onglet. Cette action est définitive.";
    confirm_delete_space_one => "Its tab goes to the archive." | "Son onglet ira dans les archives.";
    confirm_delete_space_tabs(count: usize) => "Its {count} tabs go to the archive." | "Ses {count} onglets iront dans les archives.";
    confirm_delete_space_action => "Delete space" | "Supprimer l’espace";
    confirm_delete_profile(name: &str) => "Delete the profile {name}?" | "Supprimer le profil {name}\u{a0}?";
    confirm_delete_profile_hint => "Its cookies, its passwords and its favourites go with it. This cannot be undone." | "Ses cookies, ses mots de passe et ses favoris disparaîtront avec lui. Cette action est définitive.";
    confirm_delete_profile_action => "Delete profile" | "Supprimer le profil";
    confirm_delete_folder(name: &str) => "Delete the folder {name}?" | "Supprimer le dossier {name}\u{a0}?";
    confirm_delete_folder_empty => "It is empty." | "Il est vide.";
    confirm_delete_folder_one => "Its tab goes to the archive." | "Son onglet ira dans les archives.";
    confirm_delete_folder_tabs(count: usize) => "Its {count} tabs go to the archive." | "Ses {count} onglets iront dans les archives.";
    confirm_delete_folder_action => "Delete folder" | "Supprimer le dossier";
    confirm_clear_archive => "Empty the archive?" | "Vider les archives\u{a0}?";
    confirm_clear_archive_hint => "The tabs it holds cannot be opened again from there." | "Vous ne pourrez plus rouvrir les onglets qui s’y trouvent.";
    confirm_clear_archive_action => "Empty archive" | "Vider les archives";
    confirm_clear_data => "Clear browsing data?" | "Effacer les données de navigation\u{a0}?";
    confirm_clear_data_hint => "Sites will forget you: you will have to sign in again. This cannot be undone." | "Les sites vous oublieront\u{a0}: il faudra vous y reconnecter. Cette action est définitive.";
    confirm_clear_data_action => "Clear data" | "Effacer les données";
    confirm_delete_board(name: &str) => "Delete the board {name}?" | "Supprimer le tableau {name}\u{a0}?";
    confirm_delete_board_hint => "Everything on it is lost. This cannot be undone." | "Tout ce qu’il contient sera perdu. Cette action est définitive.";
    confirm_delete_board_action => "Delete board" | "Supprimer le tableau";
    confirm_open_file(name: &str) => "Open {name}?" | "Ouvrir {name}\u{a0}?";
    confirm_open_file_hint => "A file of this kind can change your computer. Open it only if you know where it comes from." | "Un fichier de ce type peut modifier votre ordinateur. Ne l’ouvrez que si vous savez d’où il vient.";
    confirm_open_file_action => "Open anyway" | "Ouvrir quand même";
    confirm_reset_passwords => "Forget every password?" | "Oublier tous les mots de passe\u{a0}?";
    confirm_reset_passwords_hint => "The key that protects them is lost, so they can no longer be read. Starting over makes room for new ones." | "La clé qui les protège est perdue\u{a0}: ils ne peuvent plus être lus. Repartir de zéro permettra d’en enregistrer de nouveaux.";
    confirm_reset_passwords_action => "Forget passwords" | "Oublier les mots de passe";
    confirm_set_passwords_aside => "Start without your passwords?" | "Repartir sans vos mots de passe\u{a0}?";
    confirm_set_passwords_aside_hint =>
        "Solstice makes a new, empty file for them. The one that cannot be opened is kept under another name."
        | "Solstice crée un nouveau fichier, vide. Celui qui ne s’ouvre pas est gardé sous un autre nom.";
    confirm_set_passwords_aside_action => "Start afresh" | "Repartir de zéro";
    confirm_quit => "Quit now?" | "Quitter maintenant\u{a0}?";
    confirm_quit_one => "A download is not finished. It will stop." | "Un téléchargement n’est pas terminé. Il s’arrêtera.";
    confirm_quit_downloads(count: usize) => "{count} downloads are not finished. They will stop." | "{count} téléchargements ne sont pas terminés. Ils s’arrêteront.";
    confirm_quit_action => "Quit" | "Quitter";
}
