//! The command bar.

use super::words;

words! {
    bar_title_new_tab => "Command bar" | "Barre de commande";
    bar_title_edit_address => "Address of this page" | "Adresse de cette page";
    bar_title_add_split => "Add a page next to this one" | "Ajouter une page à côté de celle-ci";
    bar_title_actions => "Actions" | "Actions";

    bar_hint_new_tab => "Search, or type an address" | "Rechercher ou saisir une adresse";
    bar_hint_add_split => "Which page goes next to this one?" | "Quelle page mettre à côté de celle-ci ?";
    bar_hint_actions => "What do you want to do?" | "Que voulez-vous faire ?";
    /// Shown in the empty field once an engine is picked.
    bar_hint_engine(engine: &str) => "Search with {engine}" | "Rechercher avec {engine}";

    /// Next to the key that picks an engine, whose keyword was typed.
    bar_offer_engine(engine: &str) => "search with {engine}" | "rechercher avec {engine}";
    bar_drop_engine(engine: &str) => "Stop searching with {engine}" | "Ne plus rechercher avec {engine}";

    bar_suggestions => "Suggestions" | "Suggestions";
    bar_no_action => "No action goes by that name" | "Aucune action ne porte ce nom";

    // What a row is.
    bar_kind_address => "Address" | "Adresse";
    bar_kind_tab => "Open tab" | "Onglet ouvert";
    bar_kind_tab_in(space: &str) => "Open in {space}" | "Ouvert dans {space}";
    bar_kind_history => "History" | "Historique";
    bar_kind_archive => "Archive" | "Archives";
    bar_kind_space => "Space" | "Espace";
    bar_kind_action => "Action" | "Action";
    bar_kind_result => "Result" | "Résultat";

    // What the keys do with the highlighted row.
    bar_open => "Open" | "Ouvrir";
    bar_go_there => "Go there" | "Y aller";
    bar_show_beside => "Show side by side" | "Afficher côte à côte";
    bar_go_to_tab => "Go to this tab" | "Aller à cet onglet";
    bar_bring_back => "Bring back" | "Rouvrir";
    bar_go_to_space => "Go to this space" | "Aller dans cet espace";
    bar_run => "Do it" | "Exécuter";
    bar_copy => "Copy" | "Copier";
    bar_in_new_tab => "In a new tab" | "Dans un nouvel onglet";
    bar_in_background => "In the background" | "En arrière-plan";
    bar_beside => "Side by side" | "Côte à côte";
    bar_forget => "Forget this page" | "Oublier cette page";
}
