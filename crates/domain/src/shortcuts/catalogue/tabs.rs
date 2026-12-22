//! Tabs and splits.

use super::{actions, numbered_actions};

actions! {
    NEW_TAB = "new-tab", Tabs, ["Cmd+T", "Ctrl+T"],
        "open blank page ouvrir nouveau nouvel onglet";
    CLOSE_TAB = "close-tab", Tabs, ["Cmd+W", "Ctrl+W"],
        "remove archive fermer archiver onglet";
    REOPEN_TAB = "reopen-tab", Tabs, ["Cmd+Shift+T", "Ctrl+Shift+T"],
        "restore undo closed rouvrir restaurer fermé onglet";
    TOGGLE_PIN = "toggle-pin", Tabs, ["Cmd+D", "Ctrl+D"],
        "pin unpin keep bookmark épingler détacher garder marque-page onglet";
    TOGGLE_FAVORITE = "toggle-favorite", Tabs, ["Cmd+Shift+D", "Ctrl+Shift+D"],
        "favourite favorite star favori tile vignette onglet";
    DUPLICATE_TAB = "duplicate-tab", Tabs, ["Cmd+Shift+K", "Ctrl+Shift+K"],
        "copy clone dupliquer copier onglet";
    RENAME_TAB = "rename-tab", Tabs, ["Cmd+Alt+R", "F2"],
        "title name renommer titre nom onglet";
    RETURN_HOME = "return-home", Tabs, ["Cmd+Shift+H", "Ctrl+Shift+H"],
        "reset pinned home address revenir accueil épinglé réinitialiser";
    COPY_ADDRESS = "copy-address", Tabs, ["Cmd+Shift+C", "Ctrl+Shift+C"],
        "url link share copier adresse lien partager";
    COPY_CLEAN_ADDRESS = "copy-clean-address", Tabs, ["", ""],
        "url link without tracking privacy copier adresse lien propre sans pistage";
    COPY_ADDRESS_AS_MARKDOWN = "copy-address-as-markdown", Tabs,
        ["Cmd+Alt+Shift+C", "Ctrl+Alt+Shift+C"],
        "url link share copier adresse lien md";
    NEXT_TAB = "next-tab", Tabs, ["Cmd+Alt+Down Cmd+Shift+]", "Ctrl+PageDown"],
        "below suivant onglet" hidden;
    PREVIOUS_TAB = "previous-tab", Tabs, ["Cmd+Alt+Up Cmd+Shift+[", "Ctrl+PageUp"],
        "above précédent onglet" hidden;
    SWITCH_TAB = "switch-tab", Tabs, ["Ctrl+Tab", "Ctrl+Tab"],
        "recent last used récent dernier onglet" hidden;
    SWITCH_TAB_BACK = "switch-tab-back", Tabs, ["Ctrl+Shift+Tab", "Ctrl+Shift+Tab"],
        "recent last used récent dernier onglet" hidden;
    MOVE_TAB_UP = "move-tab-up", Tabs, ["Cmd+Alt+Shift+Up", "Ctrl+Shift+PageUp"],
        "reorder déplacer monter onglet" hidden;
    MOVE_TAB_DOWN = "move-tab-down", Tabs, ["Cmd+Alt+Shift+Down", "Ctrl+Shift+PageDown"],
        "reorder déplacer descendre onglet" hidden;
    CLEAR_TODAY = "clear-today", Tabs, ["Cmd+Alt+K", "Ctrl+Alt+K"],
        "archive all close clean vider nettoyer fermer aujourd'hui onglets";
    TIDY_TITLES = "tidy-titles", Tabs, ["", ""],
        "clean shorten names ranger raccourcir titres noms onglets";

    SPLIT_RIGHT = "split-right", Splits, ["Cmd+\\", "Ctrl+\\"],
        "side by side column pane scinder partager droite côte à côte colonne volet";
    SPLIT_BELOW = "split-below", Splits, ["Cmd+Shift+\\", "Ctrl+Shift+\\"],
        "row stack pane scinder partager dessous ligne volet";
    FOCUS_NEXT_PANE = "focus-next-pane", Splits, ["F6", "F6"],
        "split other scindé volet suivant" hidden;
    FOCUS_PREVIOUS_PANE = "focus-previous-pane", Splits, ["Shift+F6", "Shift+F6"],
        "split other scindé volet précédent" hidden;
    CLOSE_PANE = "close-pane", Splits, ["Cmd+Alt+W", "Ctrl+Alt+W"],
        "split remove scindé fermer volet";
    SEPARATE_SPLIT = "separate-split", Splits, ["Cmd+Alt+\\", "Ctrl+Alt+\\"],
        "unsplit apart séparer dissocier volets scindé";
}

numbered_actions!(
    GO_TO_TAB = "go-to-tab",
    Tabs,
    ["Cmd+", "Ctrl+"],
    "jump aller onglet"
);
