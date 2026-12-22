//! What sites may learn, and what to forget.

use crate::words::{Words, words};
use solstice_domain::library::TimeRange;
use std::borrow::Cow;

impl Words {
    pub fn period(self, range: TimeRange) -> Cow<'static, str> {
        match range {
            TimeRange::LastHour => self.settings_last_hour(),
            TimeRange::LastDay => self.settings_last_day(),
            TimeRange::LastWeek => self.settings_last_week(),
            TimeRange::LastMonth => self.settings_last_month(),
            TimeRange::All => self.settings_all_time(),
        }
    }
}

words! {
    settings_on_sites => "On sites" | "Sur les sites";
    settings_trackers => "Block trackers" | "Bloquer les pisteurs";
    settings_trackers_hint =>
        "Ads and the scripts that follow you from site to site are not loaded."
        | "Les publicités et les scripts qui vous suivent de site en site ne sont pas chargés.";
    settings_cookies => "Refuse cookies from other sites" | "Refuser les cookies des autres sites";
    settings_cookies_hint =>
        "A site cannot recognise you on another one. Some sign-in buttons may stop working."
        | "Un site ne peut pas vous reconnaître sur un autre. Certains boutons de connexion peuvent cesser de fonctionner.";
    settings_https => "Prefer secure connections" | "Préférer les connexions sécurisées";
    settings_https_hint =>
        "An address you type without http:// opens with https://."
        | "Une adresse saisie sans http:// s’ouvre avec https://.";
    settings_gpc => "Tell sites not to sell your data" | "Demander aux sites de ne pas vendre vos données";
    settings_gpc_hint =>
        "Sends the Global Privacy Control signal, which some laws oblige sites to respect."
        | "Envoie le signal Global Privacy Control, que certaines lois obligent les sites à respecter.";

    settings_exceptions => "Sites where trackers are let through" | "Sites où les pisteurs passent";
    settings_exceptions_hint =>
        "If a page does not work, try letting its trackers through. This is also in the panel of the site, beside its address."
        | "Si une page ne marche pas, essayez de laisser passer ses pisteurs. Ce réglage est aussi dans le panneau du site, à côté de son adresse.";
    settings_exception_site => "Name of the site" | "Nom du site";
    settings_block_again(site: &str) => "Block trackers on {site} again" | "Bloquer à nouveau les pisteurs sur {site}";

    settings_permissions => "Permissions of sites" | "Autorisations des sites";
    settings_permissions_hint =>
        "What you answered when a site asked for something. A site shown inside another one is listed under its own name."
        | "Ce que vous avez répondu aux demandes des sites. Un site affiché dans un autre figure sous son propre nom.";
    settings_no_permission =>
        "No site has been given an answer to remember."
        | "Vous n’avez donné à aucun site une réponse à retenir.";
    settings_permission_of(site: &str, permission: &str) => "{site}: {permission}" | "{site}\u{a0}: {permission}";
    settings_forget_answers(site: &str) => "Forget the answers given to {site}" | "Oublier les réponses données à {site}";

    settings_clear => "Clear browsing data" | "Effacer les données de navigation";
    settings_clear_of(profile: &str) => "Of the profile {profile}." | "Celles du profil {profile}.";
    settings_clear_private =>
        "A private window forgets everything when it closes. To clear the rest, open the settings in another window."
        | "Une fenêtre privée oublie tout quand elle se ferme. Pour effacer le reste, ouvrez les réglages dans une autre fenêtre.";
    settings_period => "Period" | "Période";
    settings_last_hour => "The last hour" | "La dernière heure";
    settings_last_day => "The last 24 hours" | "Les dernières 24 heures";
    settings_last_week => "The last 7 days" | "Les 7 derniers jours";
    settings_last_month => "The last 30 days" | "Les 30 derniers jours";
    settings_all_time => "Since the beginning" | "Depuis le début";
    settings_clear_history => "History" | "Historique";
    settings_clear_history_hint => "The list of the pages you visited." | "La liste des pages visitées.";
    settings_clear_cookies => "Cookies and data of sites" | "Cookies et données des sites";
    settings_clear_cookies_hint =>
        "Signs you out everywhere. All of it goes, whatever the period."
        | "Vous déconnecte de partout. Tout part, quelle que soit la période.";
    settings_clear_cache => "Files kept to go faster" | "Fichiers gardés pour aller plus vite";
    settings_clear_cache_hint =>
        "Pages load them again. All of it goes, whatever the period."
        | "Les pages les rechargeront. Tout part, quelle que soit la période.";
    settings_clear_button => "Clear…" | "Effacer…";
}
