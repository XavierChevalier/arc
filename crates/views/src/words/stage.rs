//! The toolbar, the pages that could not be shown, the menu of a page.

use super::words;

words! {
    // Toolbar.
    page_back => "Back" | "Page précédente";
    page_forward => "Forward" | "Page suivante";
    page_reload => "Reload" | "Actualiser";
    page_stop_loading => "Stop loading" | "Arrêter le chargement";
    page_edit_address => "Edit address" | "Modifier l’adresse";
    page_no_address => "Search or enter an address" | "Rechercher ou saisir une adresse";
    page_about_site => "About this site" | "À propos de ce site";
    page_loading => "Loading" | "Chargement";
    /// On the button that brings a site back to its natural size.
    page_zoomed(percentage: &str) => "Shown at {percentage}. Return to actual size" | "Page affichée à {percentage}. Revenir à la taille réelle";
    /// On the button of a mini window that moves its page to a space.
    page_keep_in(space: &str) => "Keep in {space}" | "Garder dans {space}";
    page_choose_space => "Choose another space" | "Choisir un autre espace";

    // Panes.
    pane_named(title: &str) => "Pane: {title}" | "Volet\u{a0}: {title}";
    pane_controls => "Pane controls" | "Commandes du volet";
    pane_divider => "Width of the panes" | "Largeur des volets";
    pane_divider_stacked => "Height of the panes" | "Hauteur des volets";
    pane_move_left => "Move left" | "Déplacer à gauche";
    pane_move_right => "Move right" | "Déplacer à droite";
    pane_move_up => "Move up" | "Déplacer vers le haut";
    pane_move_down => "Move down" | "Déplacer vers le bas";
    pane_stack => "One above the other" | "L’un au-dessus de l’autre";
    pane_side_by_side => "Side by side" | "Côte à côte";
    pane_detach => "Take out of the split" | "Sortir de la vue partagée";
    pane_close => "Close" | "Fermer";

    // Nothing to show.
    clear_sky => "Clear sky" | "Ciel dégagé";
    clear_sky_hint => "Nothing is open in this space." | "Rien n’est ouvert dans cet espace.";
    clear_sky_mini => "Where to?" | "Où allons-nous\u{a0}?";

    // The page is not here.
    tab_unreadable_hint => "Solstice only opens pages and files. This tab was saved or received with something else." | "Solstice n’ouvre que des pages et des fichiers. Cet onglet a été enregistré ou reçu avec autre chose.";
    tab_elsewhere => "This page is in another window" | "Cette page est dans une autre fenêtre";
    tab_elsewhere_hint => "A page can only be in one place at a time." | "Une page ne peut être qu’à un seul endroit à la fois.";
    tab_bring_here => "Bring it here" | "L’afficher ici";
    tab_go_there => "Go to the other window" | "Aller à l’autre fenêtre";

    // The page stopped.
    page_crashed => "This page stopped working" | "Cette page s’est arrêtée";
    page_crashed_hint => "Your other tabs are fine. What you typed in this one may be lost." | "Vos autres onglets vont bien. Ce que vous aviez saisi dans celui-ci est peut-être perdu.";
    page_try_again => "Try again" | "Réessayer";

    // The page could not be shown.
    trouble_offline => "You are offline" | "Vous êtes hors connexion";
    trouble_offline_hint => "Check the cable or the Wi-Fi, then try again." | "Vérifiez le câble ou le Wi-Fi, puis réessayez.";
    trouble_unknown_host(host: &str) => "{host} cannot be found" | "{host} est introuvable";
    trouble_unknown_host_hint => "Check the spelling of the address. If it is right, the site may have moved or closed." | "Vérifiez l’orthographe de l’adresse. Si elle est juste, le site a pu déménager ou fermer.";
    trouble_refused(host: &str) => "{host} does not answer" | "{host} ne répond pas";
    trouble_refused_hint => "The computer is there, but nothing on it accepts visits. The site may be under repair: try again later." | "L’ordinateur est bien là, mais rien n’y accepte de visite. Le site est peut-être en travaux\u{a0}: réessayez plus tard.";
    trouble_slow(host: &str) => "{host} takes too long to answer" | "{host} met trop de temps à répondre";
    trouble_slow_hint => "The site may be crowded, or your connection weak. Try again in a moment." | "Le site est peut-être très fréquenté, ou votre connexion faible. Réessayez dans un instant.";
    trouble_cut(host: &str) => "The connection to {host} was cut" | "La connexion à {host} a été coupée";
    trouble_cut_hint => "It started well, then stopped. Trying again is often enough." | "Elle avait bien commencé, puis s’est arrêtée. Réessayer suffit souvent.";
    trouble_redirects(host: &str) => "{host} goes round in circles" | "{host} tourne en rond";
    trouble_redirects_hint => "Its pages keep sending to one another. Clearing the data of the site often helps." | "Ses pages se renvoient sans cesse l’une à l’autre. Effacer les données du site aide souvent.";
    trouble_unsafe(host: &str) => "No safe connection to {host}" | "Pas de connexion sûre à {host}";
    trouble_unsafe_hint => "The site and the browser could not agree on a way to keep what you exchange secret." | "Le site et le navigateur n’ont pas trouvé d’accord pour garder vos échanges secrets.";
    trouble_blocked => "This page was blocked" | "Cette page a été bloquée";
    trouble_blocked_hint => "A filter or a rule of the network stopped it before it was sent." | "Un filtre ou une règle du réseau l’a arrêtée avant l’envoi.";
    trouble_no_file => "This file does not exist" | "Ce fichier n’existe pas";
    trouble_no_file_hint => "It may have been moved, renamed or deleted." | "Il a peut-être été déplacé, renommé ou supprimé.";
    trouble_address => "This address does not lead to a page" | "Cette adresse ne mène à aucune page";
    trouble_address_hint => "Check it for a missing or an extra letter." | "Vérifiez qu’il n’y manque pas une lettre, et qu’il n’y en a pas une de trop.";
    trouble_other(host: &str) => "{host} cannot be shown" | "Impossible d’afficher {host}";
    trouble_other_hint => "Something went wrong on the way. Try again in a moment." | "Quelque chose s’est mal passé en chemin. Réessayez dans un instant.";
    /// Stands for the host when the address has none.
    trouble_this_page => "This page" | "Cette page";

    // Find bar.
    find_in_page => "Find in page" | "Rechercher dans la page";
    find_count(current: u32, total: u32) => "{current} of {total}" | "{current} sur {total}";
    find_nothing => "Not found" | "Introuvable";
    find_next => "Next match" | "Résultat suivant";
    find_previous => "Previous match" | "Résultat précédent";
    find_close => "Close search" | "Fermer la recherche";

    // Preview.
    preview_named(title: &str) => "Preview: {title}" | "Aperçu\u{a0}: {title}";
    preview_controls => "Preview controls" | "Commandes de l’aperçu";
    preview_close => "Close preview" | "Fermer l’aperçu";
    preview_keep => "Keep as a tab" | "Garder dans un onglet";
    preview_split => "Open side by side" | "Ouvrir côte à côte";
}

words! {
    // Menu of a page.
    page_menu => "Page menu" | "Menu de la page";
    page_menu_link_tab => "Open in a new tab" | "Ouvrir dans un nouvel onglet";
    page_menu_link_behind => "Open in the background" | "Ouvrir en arrière-plan";
    page_menu_link_preview => "Preview" | "Ouvrir en aperçu";
    page_menu_link_split => "Open side by side" | "Ouvrir côte à côte";
    page_menu_link_mini => "Open in a mini window" | "Ouvrir dans une mini-fenêtre";
    page_menu_link_copy => "Copy link" | "Copier le lien";
    page_menu_link_save => "Download linked file" | "Télécharger le fichier lié";
    page_menu_image_tab => "Open picture in a new tab" | "Ouvrir l’image dans un nouvel onglet";
    page_menu_image_save => "Save picture" | "Enregistrer l’image";
    page_menu_image_copy => "Copy address of picture" | "Copier l’adresse de l’image";
    page_menu_search(words: &str) => "Search for “{words}”" | "Rechercher «\u{a0}{words}\u{a0}»";
    page_menu_undo => "Undo" | "Annuler";
    page_menu_redo => "Redo" | "Rétablir";
    page_menu_cut => "Cut" | "Couper";
    page_menu_copy => "Copy" | "Copier";
    page_menu_paste => "Paste" | "Coller";
    page_menu_paste_plain => "Paste without style" | "Coller sans mise en forme";
    page_menu_select_all => "Select all" | "Tout sélectionner";
    page_menu_no_suggestion => "No suggestion" | "Aucune suggestion";
    page_menu_find => "Find in page" | "Rechercher dans la page";
    page_menu_copy_address => "Copy address of page" | "Copier l’adresse de la page";
    page_menu_print => "Print" | "Imprimer";
    page_menu_pdf => "Save as PDF" | "Enregistrer en PDF";
    page_menu_source => "View source" | "Afficher le code source";
    page_menu_inspect => "Inspect" | "Inspecter";
}
