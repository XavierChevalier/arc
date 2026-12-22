//! The list of passwords, its vault, and what comes from another browser.

use super::{Words, words};
use solstice_application::features::import::ImportSource;
use solstice_domain::importing::ImportFormat;
use std::borrow::Cow;

impl Words {
    pub(crate) fn import_contents(self, source: &ImportSource) -> Cow<'static, str> {
        match (source.format, source.history.is_some()) {
            (ImportFormat::ChromiumBookmarks | ImportFormat::BookmarksHtml, false) => {
                self.import_bookmarks()
            }
            (ImportFormat::ChromiumBookmarks | ImportFormat::BookmarksHtml, true)
            | (ImportFormat::FirefoxPlaces, _) => self.import_bookmarks_and_history(),
            (ImportFormat::SidebarJson, false) => self.import_sidebar(),
            (ImportFormat::SidebarJson, true) => self.import_sidebar_and_history(),
            (ImportFormat::ChromiumHistory, _) => self.import_history(),
        }
    }

    /// "1 link", "2 links".
    pub(crate) fn import_links(self, count: usize) -> Cow<'static, str> {
        match count {
            1 => self.import_one_link(),
            _ => self.import_many_links(count),
        }
    }

    pub(crate) fn import_spaces(self, count: usize) -> Cow<'static, str> {
        match count {
            1 => self.import_one_space(),
            _ => self.import_many_spaces(count),
        }
    }

    pub(crate) fn import_visits(self, count: usize) -> Cow<'static, str> {
        match count {
            1 => self.import_one_visit(),
            _ => self.import_many_visits(count),
        }
    }
}

words! {
    // On the login form of a page.
    account_saved => "Passwords saved for this site" | "Mots de passe enregistrés pour ce site";
    account_fill_with => "Fill in with" | "Remplir avec";
    account_elsewhere(name: &str, site: &str) => "{name} on {site}" | "{name} sur {site}";

    // The list.
    vault_search => "Search the passwords" | "Rechercher un mot de passe";
    vault_new => "New password" | "Nouveau mot de passe";
    vault_lock => "Lock" | "Verrouiller";
    vault_saved => "Saved on this computer" | "Enregistrés sur cet ordinateur";
    vault_no_name => "No user name" | "Sans nom d’utilisateur";
    vault_hides_soon => "It hides by itself after 30 seconds." | "Il se masque tout seul au bout de 30 secondes.";
    vault_not_found(query: &str) => "No password for “{query}”" | "Aucun mot de passe pour « {query}\u{a0}»";
    vault_not_found_note => "Try the name of the site, or yours on that site." | "Essayez le nom du site, ou le vôtre sur ce site.";
    vault_reveal => "Show the password" | "Afficher le mot de passe";
    vault_hide => "Hide the password" | "Masquer le mot de passe";
    vault_copy => "Copy the password" | "Copier le mot de passe";
    vault_delete => "Delete the password…" | "Supprimer le mot de passe…";
    vault_password_of(site: &str) => "Password for {site}" | "Mot de passe pour {site}";
    vault_is_empty => "No passwords yet" | "Aucun mot de passe pour l’instant";
    vault_empty_note =>
        "Sign in to a site, and Solstice will offer to keep your password here."
        | "Connectez-vous à un site : Solstice vous proposera de garder le mot de passe ici.";
    vault_never_saved => "Never saved for these sites" | "Jamais enregistrés pour ces sites";
    vault_offer_again => "Offer again" | "Proposer à nouveau";
    vault_offer_again_for(site: &str) => "Offer again to save passwords for {site}" | "Proposer à nouveau d’enregistrer les mots de passe de {site}";

    // How they are kept.
    vault_kept => "How they are kept" | "Comment ils sont gardés";
    vault_offer => "Offer to save passwords" | "Proposer d’enregistrer les mots de passe";
    vault_offer_note =>
        "When you sign in to a site, except in a private window."
        | "Quand vous vous connectez à un site, sauf dans une fenêtre privée.";
    vault_encrypted => "Encrypted" | "Chiffrés";
    vault_by_keychain =>
        "The key is in the keyring of your system, which opens with your session."
        | "La clé est dans le trousseau de votre système, qui s’ouvre avec votre session.";
    vault_by_passphrase =>
        "Only your passphrase opens them."
        | "Seule votre phrase secrète les ouvre.";
    vault_use_passphrase => "Use a passphrase…" | "Utiliser une phrase secrète…";
    vault_change_passphrase => "Change it…" | "La changer…";
    vault_erase => "Erase all the passwords" | "Effacer tous les mots de passe";
    vault_erase_note => "Those of every profile, for good." | "Ceux de tous les profils, définitivement.";
    vault_erase_action => "Erase…" | "Effacer…";

    // The passphrase.
    vault_passphrase => "Passphrase" | "Phrase secrète";
    vault_read_passphrase => "Show what is typed" | "Afficher la saisie";
    vault_mask_passphrase => "Hide what is typed" | "Masquer la saisie";
    vault_locked => "Your passwords are locked" | "Vos mots de passe sont verrouillés";
    vault_locked_note => "Type your passphrase to open them." | "Saisissez votre phrase secrète pour les ouvrir.";
    vault_unlock => "Unlock" | "Déverrouiller";
    vault_forgotten => "Forgotten? Erase everything…" | "Oubliée ? Tout effacer…";
    vault_wrong => "This is not the right passphrase." | "Ce n’est pas la bonne phrase secrète.";
    vault_too_short =>
        "At least 8 characters. A few words do very well."
        | "Au moins 8 caractères. Quelques mots font très bien l’affaire.";
    vault_choose => "Choose a passphrase" | "Choisissez une phrase secrète";
    vault_choose_note =>
        "Solstice will ask for it each time it starts. Nobody can find it again for you: keep a copy in a safe place."
        | "Solstice la demandera à chaque démarrage. Personne ne pourra la retrouver à votre place : gardez-en une copie en lieu sûr.";
    vault_choose_action => "Protect my passwords" | "Protéger mes mots de passe";
    vault_cancel => "Cancel" | "Annuler";

    // When something is wrong.
    vault_no_keychain => "The keyring of your system does not answer" | "Le trousseau de votre système ne répond pas";
    vault_no_keychain_empty =>
        "Solstice keeps there the key that encrypts your passwords. You can do without it, and protect them with a passphrase of your own."
        | "Solstice y garde la clé qui chiffre vos mots de passe. Vous pouvez vous en passer, et les protéger avec une phrase secrète à vous.";
    vault_no_keychain_full =>
        "Your passwords are still here, but the key that opens them is in the keyring. Unlock it, then try again."
        | "Vos mots de passe sont toujours là, mais la clé qui les ouvre s’y trouve. Déverrouillez le trousseau, puis réessayez.";
    vault_try_again => "Try again" | "Réessayer";
    vault_key_lost => "The key to your passwords is gone" | "La clé de vos mots de passe a disparu";
    vault_key_lost_note =>
        "It was in the keyring of your system, which was probably reset. Without it, nobody can read them any more. If you have no copy of that keyring, erase them and start afresh."
        | "Elle était dans le trousseau de votre système, qui a sans doute été réinitialisé. Sans elle, plus personne ne peut les lire. Si vous n’avez pas de copie de ce trousseau, effacez-les et repartez de zéro.";
    vault_start_afresh => "Erase and start afresh…" | "Effacer et repartir de zéro…";
    vault_unreadable => "Your passwords cannot be opened" | "Vos mots de passe ne peuvent pas être ouverts";
    vault_damaged(file: &str) =>
        "“{file}” is damaged. If you have a copy of this file, put it back in its place, then try again. Otherwise, start afresh: the damaged one stays on your disk."
        | "«\u{a0}{file}\u{a0}» est abîmé. Si vous avez une copie de ce fichier, remettez-la à sa place, puis réessayez. Sinon, repartez de zéro\u{a0}: le fichier abîmé restera sur votre disque.";
    vault_too_recent(file: &str) =>
        "“{file}” comes from a newer version of Solstice, which can still open it. This one can only start afresh: the file stays on your disk."
        | "«\u{a0}{file}\u{a0}» vient d’une version plus récente de Solstice, qui saura encore l’ouvrir. Celle-ci ne peut que repartir de zéro\u{a0}: le fichier restera sur votre disque.";
    vault_access_denied(file: &str) =>
        "Your system does not let Solstice open “{file}”. Check who may read and change this file, then try again."
        | "Votre système ne laisse pas Solstice ouvrir «\u{a0}{file}\u{a0}». Vérifiez qui a le droit de lire et de modifier ce fichier, puis réessayez.";
    vault_disk_full =>
        "The disk is full. Make some room, then try again."
        | "Le disque est plein. Libérez de la place, puis réessayez.";
    vault_disk_failed(reason: &str) => "The system gave this reason: {reason}" | "Le système donne cette raison\u{a0}: {reason}";
    vault_leave_file => "Start afresh…" | "Repartir de zéro…";

    // Making one.
    vault_made => "A strong password" | "Un mot de passe solide";
    vault_made_note =>
        "Paste it where the site asks for a new one. Solstice will offer to keep it."
        | "Collez-le là où le site en demande un nouveau. Solstice proposera de le garder.";
    vault_made_label => "The new password" | "Le nouveau mot de passe";
    vault_length => "Length" | "Longueur";
    vault_characters(count: usize) => "{count} characters" | "{count} caractères";
    vault_lowercase => "a–z" | "a–z";
    vault_uppercase => "A–Z" | "A–Z";
    vault_digits => "0–9" | "0–9";
    vault_symbols => "Symbols" | "Symboles";
    vault_no_lookalikes => "No look-alikes such as l and 1" | "Sans sosies comme l et 1";
    vault_another => "Another one" | "Un autre";
    vault_made_copy => "Copy" | "Copier";
    vault_made_close => "Close" | "Fermer";

    // "Are you sure?"
    vault_confirm_delete(site: &str) => "Delete the password for {site}?" | "Supprimer le mot de passe pour {site}\u{a0}?";
    vault_confirm_delete_note =>
        "Your account on the site does not change, but Solstice will no longer know how to open it."
        | "Votre compte sur le site ne change pas, mais Solstice ne saura plus l’ouvrir.";
    vault_confirm_delete_action => "Delete" | "Supprimer";
}

words! {
    import_from_browsers => "From another browser" | "Depuis un autre navigateur";
    import_looking => "Looking for the browsers of this computer" | "Recherche des navigateurs de cet ordinateur";
    import_no_browser => "No other browser was found on this computer." | "Aucun autre navigateur n’a été trouvé sur cet ordinateur.";
    import_look_again => "Look again" | "Chercher à nouveau";
    import_bookmarks => "Bookmarks" | "Signets";
    import_sidebar => "Spaces, pinned tabs and favourites" | "Espaces, onglets épinglés et favoris";
    import_history => "History" | "Historique";
    import_bookmarks_and_history => "Bookmarks and history" | "Signets et historique";
    import_sidebar_and_history =>
        "Spaces, pinned tabs, favourites and history"
        | "Espaces, onglets épinglés, favoris et historique";
    import_action => "Import…" | "Importer…";
    import_action_from(name: &str) => "Import from {name}" | "Importer depuis {name}";
    import_from_file => "From a file" | "Depuis un fichier";
    import_from_file_note =>
        "Every browser can export its bookmarks in an HTML file."
        | "Tous les navigateurs savent exporter leurs signets dans un fichier HTML.";
    import_choose_file => "Choose a file…" | "Choisir un fichier…";
    import_reading => "Reading the file…" | "Lecture du fichier…";

    import_found => "Here is what can come with you" | "Voici ce qui peut vous suivre";
    import_found_note =>
        "Nothing you already have is replaced."
        | "Rien de ce que vous avez déjà n’est remplacé.";
    import_nothing => "There is nothing to bring from this file." | "Il n’y a rien à reprendre dans ce fichier.";
    import_one_link => "1 link" | "1 lien";
    import_many_links(count: usize) => "{count} links" | "{count} liens";
    import_one_space => "1 space" | "1 espace";
    import_many_spaces(count: usize) => "{count} spaces" | "{count} espaces";
    import_one_visit => "1 page of the history" | "1 page de l’historique";
    import_many_visits(count: usize) => "{count} pages of the history" | "{count} pages de l’historique";
    import_add => "Add to Solstice" | "Ajouter à Solstice";
    import_give_up => "Cancel" | "Annuler";
    import_close => "Close" | "Fermer";

    import_unreadable =>
        "This file could not be read. Check that it is still there and that you are allowed to open it."
        | "Ce fichier n’a pas pu être lu. Vérifiez qu’il est toujours là et que vous avez le droit de l’ouvrir.";
    import_too_large =>
        "This file is too large to hold bookmarks. Choose another one."
        | "Ce fichier est trop gros pour contenir des signets. Choisissez-en un autre.";
    import_not_recognised =>
        "Solstice does not recognise this file. In the other browser, export the bookmarks as HTML, then choose that file."
        | "Solstice ne reconnaît pas ce fichier. Dans l’autre navigateur, exportez les signets en HTML, puis choisissez ce fichier.";

    import_export => "Leave with everything" | "Partir avec tout";
    import_export_note =>
        "Your pinned tabs and favourites, in a file that every browser can read."
        | "Vos onglets épinglés et vos favoris, dans un fichier que tous les navigateurs savent lire.";
    import_export_action => "Export…" | "Exporter…";
}
