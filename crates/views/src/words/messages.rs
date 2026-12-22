//! Toasts and problems.

use super::{Words, words};
use crate::stage::names;
use solstice_application::features::toasts::{Message, Offer, Problem};
use solstice_application::ports::storage::StorageError;
use std::borrow::Cow;
use std::path::Path;

impl Words {
    /// What a toast says.
    pub fn message(self, message: &Message) -> Cow<'static, str> {
        match message {
            Message::AddressCopied => self.toast_address_copied(),
            Message::MarkdownCopied => self.toast_markdown_copied(),
            Message::TextCopied => self.toast_text_copied(),
            Message::PasswordCopied => self.toast_password_copied(),
            Message::PasswordSaved => self.toast_password_saved(),
            Message::TabsArchived(1) => self.toast_tab_archived(),
            Message::TabsArchived(count) => self.toast_tabs_archived(*count),
            Message::TabsSorted => self.toast_tabs_sorted(),
            Message::LinkOpenedIn { space } => self.toast_link_opened(space),
            Message::DownloadStarted { file_name } => self.toast_download_started(file_name),
            Message::DownloadFinished { file_name } => self.toast_download_finished(file_name),
            Message::DownloadFailed { file_name } => self.toast_download_failed(file_name),
            Message::PictureCopied => self.toast_picture_copied(),
            Message::PictureSaved { path } => self.toast_picture_saved(&file_name(path)),
            Message::PictureAdded { board } => self.toast_picture_added(board),
            Message::PdfSaved { path } => self.toast_pdf_saved(&file_name(path)),
            Message::TweakCopied => self.toast_tweak_copied(),
            Message::TweaksAdded(1) => self.toast_tweak_added(),
            Message::TweaksAdded(count) => self.toast_tweaks_added(*count),
            Message::BookmarksImported { tabs: 1 } => self.toast_bookmark_imported(),
            Message::BookmarksImported { tabs } => self.toast_bookmarks_imported(*tabs),
            Message::HistoryImported { pages: 1 } => self.toast_page_imported(),
            Message::HistoryImported { pages } => self.toast_pages_imported(*pages),
            Message::BookmarksExported { path } => self.toast_bookmarks_exported(&file_name(path)),
            Message::PopupBlocked { host } => self.toast_popup_blocked(host),
            Message::PageCoversWindow { host: Some(host) } => {
                self.toast_page_covers(&names::shortened(host))
            }
            Message::PageCoversWindow { host: None } => {
                self.toast_page_covers(&self.ask_unknown_site())
            }
            Message::DataCleared => self.toast_data_cleared(),
            Message::DefaultBrowser => self.toast_default_browser(),
            Message::Problem(problem) => self.problem(problem),
        }
    }

    /// What happened, and what to do.
    pub fn problem(self, problem: &Problem) -> Cow<'static, str> {
        match problem {
            Problem::FavoritesFull => self.problem_favorites_full(),
            Problem::FolderTooDeep => self.problem_folder_too_deep(),
            Problem::SplitFull => self.problem_split_full(),
            Problem::LastSpace => self.problem_last_space(),
            Problem::ProfileInUse => self.problem_profile_in_use(),
            Problem::BlankName => self.problem_blank_name(),
            Problem::AddressRefused => self.problem_address_refused(),
            Problem::ClipboardEmpty => self.problem_clipboard_empty(),
            Problem::NotATweak => self.problem_not_a_tweak(),
            Problem::ImageUnreadable => self.problem_image_unreadable(),
            Problem::CaptureFailed => self.problem_capture_failed(),
            Problem::NothingToCapture => self.problem_nothing_to_capture(),
            Problem::PdfFailed => self.problem_pdf_failed(),
            Problem::VaultLocked => self.problem_vault_locked(),
            Problem::NoKeychain => self.problem_no_keychain(),
            Problem::VaultKeyLost => self.problem_vault_key_lost(),
            Problem::PasswordAltered => self.problem_password_altered(),
            Problem::VaultOnDisk(error) => self.problem_vault_on_disk(&self.storage(error)),
            Problem::NotSaved(error) => self.problem_not_saved(&self.storage(error)),
            Problem::Recovered => self.problem_recovered(),
            Problem::StartedOver => self.problem_started_over(),
            Problem::HistoryNotKept(error) => self.problem_history_not_kept(&self.storage(error)),
            Problem::HistoryUnchanged(error) => {
                self.problem_history_unchanged(&self.storage(error))
            }
            Problem::HistoryLeftBehind => self.problem_history_left_behind(),
            Problem::NotDefaultBrowser => self.problem_not_default_browser(),
            Problem::System(reason) => self.problem_system(reason),
        }
    }

    /// Why the disk refused, to be read after a colon.
    pub fn storage(self, error: &StorageError) -> Cow<'static, str> {
        match error {
            StorageError::Damaged(name) => self.storage_damaged(name),
            StorageError::TooRecent(name) => self.storage_too_recent(name),
            StorageError::AccessDenied(name) => self.storage_access_denied(name),
            StorageError::DiskFull => self.storage_disk_full(),
            StorageError::Failed(reason) => reason.clone().into(),
        }
    }

    pub fn offer(self, offer: Offer) -> Cow<'static, str> {
        match offer {
            Offer::Undo => self.offer_undo(),
            Offer::Show => self.offer_show(),
            Offer::Open => self.offer_open(),
            Offer::Retry => self.offer_retry(),
        }
    }
}

/// People look for a file by its name; the folder is one click away.
fn file_name(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}

words! {
    toast_address_copied => "Address copied" | "Adresse copiée";
    toast_markdown_copied => "Markdown link copied" | "Lien Markdown copié";
    toast_text_copied => "Text copied" | "Texte copié";
    toast_password_copied => "Password copied" | "Mot de passe copié";
    toast_password_saved => "Password saved" | "Mot de passe enregistré";
    toast_tab_archived => "Tab archived" | "Onglet archivé";
    toast_tabs_archived(count: usize) => "{count} tabs archived" | "{count} onglets archivés";
    toast_tabs_sorted => "Tabs sorted by site" | "Onglets rangés par site";
    toast_link_opened(space: &str) => "Link opened in {space}" | "Lien ouvert dans {space}";
    toast_download_started(file: &str) => "Downloading {file}" | "Téléchargement de {file}";
    toast_download_finished(file: &str) => "{file} is here" | "{file} est arrivé";
    toast_download_failed(file: &str) => "{file} could not be downloaded" | "{file} n’a pas pu être téléchargé";
    toast_picture_copied => "Picture copied" | "Image copiée";
    toast_picture_saved(file: &str) => "Picture saved: {file}" | "Image enregistrée\u{a0}: {file}";
    toast_picture_added(board: &str) => "Picture added to {board}" | "Image ajoutée à {board}";
    toast_pdf_saved(file: &str) => "PDF saved: {file}" | "PDF enregistré\u{a0}: {file}";
    toast_tweak_copied => "Tweak copied, ready to share" | "Retouche copiée, prête à partager";
    toast_tweak_added => "Tweak added" | "Retouche ajoutée";
    toast_tweaks_added(count: usize) => "{count} tweaks added" | "{count} retouches ajoutées";
    toast_bookmark_imported => "1 bookmark brought in" | "1 signet importé";
    toast_page_imported => "1 page added to the history" | "1 page ajoutée à l’historique";
    toast_pages_imported(count: usize) => "{count} pages added to the history" | "{count} pages ajoutées à l’historique";
    toast_bookmarks_imported(count: usize) => "{count} bookmarks brought in" | "{count} signets importés";
    toast_bookmarks_exported(file: &str) => "Bookmarks saved: {file}" | "Signets enregistrés\u{a0}: {file}";
    toast_popup_blocked(host: &str) => "{host} tried to open a window by itself" | "{host} a voulu ouvrir une fenêtre sans vous demander";
    toast_page_covers(site: &str) => "{site} covers the whole screen. Press Esc to go back." | "{site} occupe tout l’écran. Appuyez sur Échap pour revenir.";
    toast_data_cleared => "Browsing data cleared" | "Données de navigation effacées";
    toast_default_browser => "Links now open in Solstice" | "Les liens s’ouvrent désormais dans Solstice";
    toast_dismiss => "Dismiss" | "Masquer";
}

words! {
    offer_undo => "Undo" | "Annuler";
    offer_show => "Show" | "Afficher";
    offer_open => "Open" | "Ouvrir";
    offer_retry => "Try again" | "Réessayer";
}

words! {
    problem_favorites_full => "Favourites are full. Remove one to make room." | "Les favoris sont au complet. Retirez-en un pour faire de la place.";
    problem_folder_too_deep => "Folders cannot go any deeper. Put this one higher up." | "Impossible d’imbriquer plus de dossiers. Placez celui-ci plus haut.";
    problem_split_full => "This split is full. Close a pane to make room." | "Cette vue partagée est complète. Fermez un volet pour faire de la place.";
    problem_last_space => "This is the last space. Make another one before deleting it." | "C’est le dernier espace. Créez-en un autre avant de le supprimer.";
    problem_profile_in_use => "A space still uses this profile. Give it another one first." | "Un espace utilise encore ce profil. Donnez-lui-en un autre d’abord.";
    problem_blank_name => "A name is needed." | "Il faut un nom.";
    problem_address_refused => "This address cannot be opened." | "Cette adresse ne peut pas être ouverte.";
    problem_clipboard_empty => "Nothing to paste: copy something first." | "Rien à coller\u{a0}: copiez d’abord quelque chose.";
    problem_not_a_tweak => "What you copied is not a tweak." | "Ce que vous avez copié n’est pas une retouche.";
    problem_image_unreadable => "This picture cannot be read. Try a PNG or a JPEG." | "Cette image est illisible. Essayez un PNG ou un JPEG.";
    problem_capture_failed => "The capture did not work. Try again once the page is loaded." | "La capture a échoué. Réessayez une fois la page chargée.";
    problem_nothing_to_capture => "Only web pages can be captured. This one belongs to the browser." | "Seules les pages web peuvent être capturées. Celle-ci fait partie du navigateur.";
    problem_pdf_failed => "The PDF could not be made. Try again once the page is loaded." | "Le PDF n’a pas pu être créé. Réessayez une fois la page chargée.";
    problem_vault_locked => "Your passwords are locked. Unlock them, then try again." | "Vos mots de passe sont verrouillés. Déverrouillez-les, puis réessayez.";
    problem_no_keychain => "The keyring of your system does not answer. Unlock it, then try again." | "Le trousseau de votre système ne répond pas. Déverrouillez-le, puis réessayez.";
    problem_vault_key_lost => "The key to your passwords is gone. See what can be done in the settings." | "La clé de vos mots de passe a disparu. Les réglages expliquent quoi faire.";
    problem_password_altered => "This password was changed outside of Solstice and cannot be read. Save it again." | "Ce mot de passe a été modifié hors de Solstice et ne peut plus être lu. Enregistrez-le à nouveau.";
    problem_vault_on_disk(reason: &str) => "Your passwords could not be read or saved: {reason}" | "Vos mots de passe n’ont pas pu être lus ou enregistrés\u{a0}: {reason}";
    problem_not_saved(reason: &str) => "Your changes could not be saved: {reason}" | "Vos modifications n’ont pas pu être enregistrées\u{a0}: {reason}";
    problem_recovered => "A file was damaged. Solstice went back to its last good version." | "Un fichier était abîmé. Solstice a repris sa dernière bonne version.";
    problem_started_over =>
        "A file could not be read, and had no good copy. Solstice kept it aside and starts over without it."
        | "Un fichier n’a pas pu être lu, ni sa copie. Solstice l’a mis de côté et repart sans lui.";
    problem_history_not_kept(reason: &str) =>
        "The pages you visit will not be remembered this time. The history could not be opened: {reason}"
        | "Les pages que vous visitez ne seront pas retenues cette fois. L’historique n’a pas pu être ouvert\u{a0}: {reason}";
    problem_history_unchanged(reason: &str) =>
        "The history could not be changed: {reason}"
        | "L’historique n’a pas pu être modifié\u{a0}: {reason}";
    problem_history_left_behind =>
        "The bookmarks are here, but the history could not be read. Close the other browser, then try again."
        | "Les signets sont là, mais l’historique n’a pas pu être lu. Fermez l’autre navigateur, puis réessayez.";
    problem_not_default_browser =>
        "Links still open elsewhere. Choose Solstice among the default applications of your system."
        | "Les liens s’ouvrent toujours ailleurs. Choisissez Solstice parmi les applications par défaut de votre système.";
    problem_system(reason: &str) => "The system refused: {reason}" | "Le système a refusé\u{a0}: {reason}";
}

words! {
    storage_damaged(name: &str) => "“{name}” is damaged" | "«\u{a0}{name}\u{a0}» est abîmé";
    storage_too_recent(name: &str) => "“{name}” comes from a newer version of Solstice" | "«\u{a0}{name}\u{a0}» vient d’une version plus récente de Solstice";
    storage_access_denied(name: &str) => "“{name}” is not yours to change" | "vous n’avez pas le droit de modifier «\u{a0}{name}\u{a0}»";
    storage_disk_full => "the disk is full" | "le disque est plein";
}
