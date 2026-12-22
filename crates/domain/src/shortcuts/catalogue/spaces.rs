//! Spaces and folders.

use super::{actions, numbered_actions};

actions! {
    NEW_SPACE = "new-space", Spaces, ["Cmd+Alt+S", "Ctrl+Alt+S"],
        "create context créer nouveau nouvel espace";
    EDIT_SPACE = "edit-space", Spaces, ["", ""],
        "theme colour color icon rename profile modifier thème couleur icône renommer profil espace";
    DELETE_SPACE = "delete-space", Spaces, ["", ""],
        "remove supprimer espace";
    NEXT_SPACE = "next-space", Spaces, ["Cmd+Alt+Right", "Alt+PageDown"],
        "right suivant espace" hidden;
    PREVIOUS_SPACE = "previous-space", Spaces, ["Cmd+Alt+Left", "Alt+PageUp"],
        "left précédent espace" hidden;
    NEW_FOLDER = "new-folder", Spaces, ["Cmd+Alt+G", "Ctrl+Alt+G"],
        "group create groupe créer nouveau dossier";
    NEW_LIVE_FOLDER = "new-live-folder", Spaces, ["", ""],
        "rss atom feed news subscribe flux actualités abonnement dossier vivant";
}

numbered_actions!(
    GO_TO_SPACE = "go-to-space",
    Spaces,
    ["Ctrl+", "Alt+"],
    "jump aller espace"
);
