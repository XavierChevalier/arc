//! Spaces and profiles.

use crate::words::{Words, words};
use std::borrow::Cow;

impl Words {
    /// What a space holds, under its name.
    pub fn settings_space_content(self, profile: &str, tabs: usize) -> Cow<'static, str> {
        match tabs {
            0 => self.settings_space_empty(profile),
            1 => self.settings_space_one(profile),
            many => self.settings_space_tabs(profile, many),
        }
    }
}

words! {
    settings_spaces_title => "Spaces" | "Espaces";
    settings_new_space => "New space" | "Nouvel espace";
    settings_space_empty(profile: &str) => "{profile} · no tab" | "{profile} · aucun onglet";
    settings_space_one(profile: &str) => "{profile} · 1 tab" | "{profile} · 1 onglet";
    settings_space_tabs(profile: &str, count: usize) => "{profile} · {count} tabs" | "{profile} · {count} onglets";
    settings_delete_space => "Delete…" | "Supprimer…";

    settings_profiles => "Profiles" | "Profils";
    settings_profiles_hint =>
        "Each profile has its own cookies, passwords and favourites. To a site, two profiles are two people."
        | "Chaque profil a ses propres cookies, mots de passe et favoris. Pour un site, deux profils sont deux personnes.";
    settings_new_profile => "New profile" | "Nouveau profil";
    settings_profile_used_by(spaces: &str) => "Used by {spaces}" | "Utilisé par {spaces}";
    settings_profile_unused => "No space uses it" | "Aucun espace ne l’utilise";
    settings_profile_archive(profile: &str) => "When to put away the unused tabs of {profile}" | "Quand ranger les onglets inutilisés de {profile}";
    settings_profile_name => "Name of the profile" | "Nom du profil";
    settings_profile_name_example => "Work, family, club…" | "Travail, famille, association…";
    settings_rename_profile(name: &str) => "Rename {name}" | "Renommer {name}";
    settings_delete_profile(name: &str) => "Delete {name}" | "Supprimer {name}";
    settings_profile_in_use =>
        "A space uses this profile: it cannot be deleted"
        | "Un espace utilise ce profil : il ne peut pas être supprimé";

    settings_when_creating => "For new ones" | "Pour les nouveaux";
    settings_profile_of_spaces => "Profile of a new space" | "Profil d’un nouvel espace";
    settings_profile_of_spaces_hint =>
        "You can still pick another one in the editor."
        | "Vous pouvez toujours en choisir un autre dans l’éditeur.";
    settings_profile_current => "The current one" | "Celui en cours";
    settings_archive_of_profiles => "Unused tabs of a new profile" | "Onglets inutilisés d’un nouveau profil";
    settings_archive_of_profiles_hint =>
        "When they go to the archive. Each profile can then have its own delay."
        | "Quand ils rejoignent les archives. Chaque profil peut ensuite avoir son propre délai.";
}
