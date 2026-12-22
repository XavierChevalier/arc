//! Questions of pages.

use super::{Words, words};
use solstice_application::ports::vocabulary::Language;
use solstice_domain::permissions::PermissionKind;
use std::borrow::Cow;

const MONTHS: [[&str; 2]; 12] = [
    ["January", "janvier"],
    ["February", "février"],
    ["March", "mars"],
    ["April", "avril"],
    ["May", "mai"],
    ["June", "juin"],
    ["July", "juillet"],
    ["August", "août"],
    ["September", "septembre"],
    ["October", "octobre"],
    ["November", "novembre"],
    ["December", "décembre"],
];

impl Words {
    /// The last day of a certificate. Months count from 1.
    pub fn certificate_day(self, year: i64, month: u8, day: u8) -> String {
        let names = MONTHS.get(usize::from(month.saturating_sub(1)));
        let [english, french] = names.copied().unwrap_or_default();
        match self.language() {
            Language::English => format!("{day} {english} {year}"),
            Language::French if day == 1 => format!("1er {french} {year}"),
            Language::French => format!("{day} {french} {year}"),
        }
    }

    /// What a site would do with a permission, after "example.com would like to".
    pub fn permission_wish(self, permission: PermissionKind) -> Cow<'static, str> {
        match permission {
            PermissionKind::Camera => self.wish_camera(),
            PermissionKind::Microphone => self.wish_microphone(),
            PermissionKind::ScreenCapture => self.wish_screen(),
            PermissionKind::Geolocation => self.wish_location(),
            PermissionKind::Notifications => self.wish_notifications(),
            PermissionKind::ClipboardRead => self.wish_clipboard(),
            PermissionKind::MidiSysex => self.wish_midi(),
            PermissionKind::PointerLock => self.wish_pointer(),
            PermissionKind::KeyboardLock => self.wish_keyboard(),
            PermissionKind::IdleDetection => self.wish_idle(),
            PermissionKind::StorageAccess => self.wish_storage(),
            PermissionKind::LocalFonts => self.wish_fonts(),
            PermissionKind::WindowManagement => self.wish_windows(),
            PermissionKind::ProtectedMedia => self.wish_protected_media(),
            PermissionKind::MultipleDownloads => self.wish_downloads(),
            PermissionKind::OpenExternalApp => self.wish_applications(),
        }
    }
}

words! {
    wish_camera => "use your camera" | "utiliser votre caméra";
    wish_microphone => "use your microphone" | "utiliser votre micro";
    wish_screen => "see your screen" | "voir votre écran";
    wish_location => "know where you are" | "savoir où vous êtes";
    wish_notifications => "send you notifications" | "vous envoyer des notifications";
    wish_clipboard => "read what you have copied" | "lire ce que vous avez copié";
    wish_midi => "control your music devices" | "piloter vos appareils de musique";
    wish_pointer => "hold and hide your pointer" | "retenir et masquer votre pointeur";
    wish_keyboard => "receive every key you press" | "recevoir toutes les touches du clavier";
    wish_idle => "know when you step away" | "savoir quand vous vous absentez";
    wish_storage => "use its cookies inside other sites" | "utiliser ses cookies au sein d’autres sites";
    wish_fonts => "see the fonts of your computer" | "voir les polices de votre ordinateur";
    wish_windows => "see your screens and place windows on them" | "connaître vos écrans et y placer des fenêtres";
    wish_protected_media => "identify this device to play protected media" | "identifier cet appareil pour lire des contenus protégés";
    wish_downloads => "download several files in a row" | "télécharger plusieurs fichiers d’affilée";
    wish_applications => "open other applications" | "ouvrir d’autres applications";
}

words! {
    // Permissions.
    ask_permission(site: &str) => "{site} would like to" | "{site} souhaite";
    ask_allow_once => "Allow this time" | "Autoriser cette fois";
    ask_allow_always => "Always allow" | "Toujours autoriser";
    ask_refuse_once => "Not now" | "Pas maintenant";
    ask_refuse_always => "Never allow" | "Ne jamais autoriser";

    // Signing in.
    ask_sign_in(site: &str) => "Sign in to {site}" | "Se connecter à {site}";
    ask_sign_in_proxy(site: &str) => "The proxy {site} asks who you are" | "Le proxy {site} demande qui vous êtes";
    ask_site_says(site: &str) => "{site} says" | "{site} indique";
    ask_sign_in_exposed => "This connection is not private: your password could be read on the way." | "Cette connexion n’est pas privée\u{a0}: votre mot de passe pourrait être lu en chemin.";
    ask_sign_in_embedded(page: &str) => "{page} shows something that comes from there. If you did not expect this question, do not answer it." | "{page} affiche un contenu qui vient de là. Si vous n’attendiez pas cette question, n’y répondez pas.";
    ask_user_name => "User name" | "Nom d’utilisateur";
    ask_password => "Password" | "Mot de passe";
    ask_sign_in_action => "Sign in" | "Se connecter";
    ask_cancel => "Cancel" | "Annuler";

    // Leaving.
    ask_leave => "Leave this page?" | "Quitter cette page\u{a0}?";
    ask_leave_closing => "Close this tab?" | "Fermer cet onglet\u{a0}?";
    ask_leave_hint(site: &str) => "What you did on {site} may not be saved." | "Ce que vous avez fait sur {site} n’est peut-être pas enregistré.";
    ask_stay => "Stay" | "Rester";
    ask_leave_action => "Leave" | "Quitter";
    ask_close_action => "Close tab" | "Fermer l’onglet";

    // Dialogs of pages.
    ask_dialog_ok => "OK" | "OK";
    ask_silence => "Show no more messages" | "Ne plus afficher de messages";
    ask_dialog_answer => "Your answer" | "Votre réponse";
    ask_unknown_site => "This page" | "Cette page";

    // Passwords.
    ask_save_password => "Save this password?" | "Enregistrer ce mot de passe\u{a0}?";
    ask_update_password => "Update this password?" | "Mettre à jour ce mot de passe\u{a0}?";
    ask_save_password_hint => "It stays on this computer, encrypted." | "Il reste sur cet ordinateur, chiffré.";
    ask_no_user_name => "No user name" | "Sans nom d’utilisateur";
    ask_save_action => "Save" | "Enregistrer";
    ask_update_action => "Update" | "Mettre à jour";
    ask_password_hidden => "Hidden password" | "Mot de passe masqué";
    ask_save_never => "Never for this site" | "Jamais pour ce site";

    // Other applications.
    ask_open_application => "Open another application?" | "Ouvrir une autre application\u{a0}?";
    ask_open_application_hint(site: &str) => "{site} wants to hand this address over to an application of your computer:" | "{site} veut confier cette adresse à une application de votre ordinateur\u{a0}:";
    ask_open_action => "Open" | "Ouvrir";
    ask_open_always => "Always for this site" | "Toujours pour ce site";

    // Files that can do harm.
    ask_dangerous_file => "Keep this file?" | "Conserver ce fichier\u{a0}?";
    ask_dangerous_file_hint(site: &str) => "A file of this kind can change your computer or read your documents. Keep it only if you trust {site}." | "Un fichier de ce type peut modifier votre ordinateur ou lire vos documents. Ne le conservez que si vous faites confiance à {site}.";
    ask_discard_action => "Discard" | "Supprimer";
    ask_keep_action => "Keep it" | "Conserver";
}

words! {
    certificate_title => "Solstice did not open this page" | "Solstice n’a pas ouvert cette page";
    certificate_risk(host: &str) => "Nothing proves that it really comes from {host}. Someone could be posing as the site to read what you type: passwords, messages, card numbers." | "Rien ne prouve qu’elle vient bien de {host}. Quelqu’un pourrait se faire passer pour le site et lire ce que vous saisissez\u{a0}: mots de passe, messages, numéros de carte.";
    certificate_expired(date: &str) => "Its certificate expired on {date}. The clock of your computer may also be wrong." | "Son certificat a expiré le {date}. L’horloge de votre ordinateur est peut-être aussi déréglée.";
    certificate_out_of_date => "Its certificate is not valid today. The clock of your computer may also be wrong." | "Son certificat n’est pas valable aujourd’hui. L’horloge de votre ordinateur est peut-être aussi déréglée.";
    certificate_unknown_issuer => "Its certificate was issued by someone your computer does not know." | "Son certificat a été délivré par quelqu’un que votre ordinateur ne connaît pas.";
    certificate_other_site => "Its certificate was made for another site." | "Son certificat a été établi pour un autre site.";
    certificate_revoked => "Its certificate was cancelled by the one who issued it." | "Son certificat a été annulé par celui qui l’a délivré.";
    certificate_weak => "Its certificate is too weak to protect anything." | "Son certificat est trop faible pour protéger quoi que ce soit.";
    certificate_other => "Its certificate could not be verified." | "Son certificat n’a pas pu être vérifié.";
    certificate_go_back => "Go back" | "Revenir en arrière";
    certificate_details => "Details" | "Détails";
    certificate_subject => "Made for" | "Établi pour";
    certificate_issuer => "Issued by" | "Délivré par";
    certificate_valid_until => "Valid until" | "Valable jusqu’au";
    certificate_fingerprint => "Fingerprint" | "Empreinte";
    certificate_code => "Reason" | "Raison";
    certificate_open_anyway => "Open anyway, without protection" | "Ouvrir quand même, sans protection";
}
