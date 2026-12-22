//! What Solstice is, what it is made of, what it contacts.

use crate::words::words;

words! {
    settings_version(version: &str) => "Version {version}" | "Version {version}";
    settings_engine_version(version: &str) => "Chromium {version}" | "Chromium {version}";
    settings_no_account => "No account, no telemetry." | "Ni compte, ni télémétrie.";

    settings_contacts => "What Solstice contacts" | "Ce que Solstice contacte";
    settings_contacts_hint =>
        "Besides the sites you open, and only for these reasons. No crash report, no statistics."
        | "En plus des sites que vous ouvrez, et seulement pour ces raisons. Pas de rapport d’incident, pas de statistiques.";
    settings_contact_engine_hint =>
        "Suggests searches while you type in the command bar."
        | "Suggère des recherches pendant que vous saisissez dans la barre de commande.";
    settings_contact_lists_hint =>
        "Gives the lists of trackers to block, renewed every four days."
        | "Donne les listes de pisteurs à bloquer, renouvelées tous les quatre jours.";
    settings_contact_feeds => "Feeds of your live folders" | "Flux de vos dossiers vivants";
    settings_contact_feeds_hint =>
        "Read now and then to fill the folders."
        | "Lus de temps en temps pour remplir les dossiers.";
    settings_contact_icons => "Sites you visit" | "Sites que vous visitez";
    settings_contact_icons_hint =>
        "Give the icons shown in the sidebar and in the history."
        | "Donnent les icônes affichées dans la barre latérale et dans l’historique.";
    settings_contact_on => "On" | "Actif";
    settings_contact_off => "Off" | "Inactif";

    settings_made_with => "Made with" | "Fait avec";
    settings_made_with_hint =>
        "Solstice stands on the work of others. Thank you to them."
        | "Solstice repose sur le travail d’autres personnes. Merci à elles.";
    settings_credit_chromium => "Shows the web pages" | "Affiche les pages web";
    settings_credit_cef => "Brings Chromium into Solstice" | "Fait entrer Chromium dans Solstice";
    settings_credit_adblock => "Recognises trackers" | "Reconnaît les pisteurs";
    settings_credit_lists => "Know who the trackers are" | "Savent qui sont les pisteurs";
    settings_credit_font => "The letters you are reading" | "Les lettres que vous lisez";
    settings_credit_database => "Keeps the history" | "Garde l’historique";
    settings_credit_libraries => "Libraries of the Rust community" | "Bibliothèques de la communauté Rust";
    settings_licence_bsd => "BSD licence" | "Licence BSD";
    settings_licence_public_domain => "Public domain" | "Domaine public";
    settings_licence_mit_apache => "MIT and Apache 2.0 licences" | "Licences MIT et Apache 2.0";
    settings_licence_mpl => "MPL 2.0 licence" | "Licence MPL 2.0";
    settings_licence_font => "SIL Open Font Licence" | "Licence SIL Open Font";
    settings_licence_lists => "GPL 3 or CC BY-SA 3.0 licence" | "Licence GPL 3 ou CC BY-SA 3.0";
}
