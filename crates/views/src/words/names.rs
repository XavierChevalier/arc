//! Names given to new things, and words of system notifications.

use super::{Words, words};
use solstice_application::ports::vocabulary::Text;
use std::borrow::Cow;

impl Words {
    pub fn name(self, text: &Text) -> Cow<'static, str> {
        match text {
            Text::DefaultProfile => self.default_profile(),
            Text::DefaultSpace => self.default_space(),
            Text::PrivateSpace => self.private_space(),
            Text::NewProfile => self.new_profile(),
            Text::NewSpace => self.new_space(),
            Text::NewFolder => self.new_folder(),
            Text::NewLiveFolder => self.new_live_folder(),
            Text::NewBoard => self.new_board(),
            Text::NewNote => self.new_note(),
            Text::ImportedFolder => self.imported_folder(),
            Text::WelcomePage => self.welcome_page(),
            Text::SettingsPage => self.settings_page(),
            Text::LibraryPage => self.library_page(),
            Text::CaptureFileName => self.capture_file_name(),
            Text::ChoosePictures => self.choose_pictures(),
            Text::PictureFiles => self.picture_files(),
            Text::DownloadFinished => self.download_finished(),
            Text::DownloadFailed => self.download_failed(),
        }
    }
}

words! {
    default_profile => "Personal" | "Personnel";
    default_space => "Home" | "Maison";
    private_space => "Private" | "Privé";
    new_profile => "New profile" | "Nouveau profil";
    new_space => "New space" | "Nouvel espace";
    new_folder => "New folder" | "Nouveau dossier";
    new_live_folder => "Live folder" | "Dossier vivant";
    new_board => "Untitled board" | "Tableau sans titre";
    new_note => "Untitled note" | "Note sans titre";
    imported_folder => "Imported" | "Importés";
    welcome_page => "Welcome" | "Bienvenue";
    settings_page => "Settings" | "Réglages";
    library_page => "Library" | "Bibliothèque";
    /// Followed by the date, in the name of a file.
    capture_file_name => "Capture" | "Capture";
    choose_pictures => "Add pictures to the board" | "Ajouter des images au tableau";
    picture_files => "Pictures" | "Images";
    download_finished => "Download finished" | "Téléchargement terminé";
    download_failed => "Download failed" | "Échec du téléchargement";
}
