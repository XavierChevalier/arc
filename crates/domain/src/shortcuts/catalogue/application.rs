//! The windows, the interface around the page, the library and the application itself.

use super::actions;

actions! {
    EDIT_ADDRESS = "edit-address", View, ["Cmd+L", "Ctrl+L"],
        "url location bar modifier adresse barre" hidden;
    SHOW_ACTIONS = "show-actions", View, ["Cmd+Shift+P", "Ctrl+Shift+P"],
        "commands palette commandes actions" hidden;
    TOGGLE_SIDEBAR = "toggle-sidebar", View, ["Cmd+Shift+B", "Ctrl+Shift+B"],
        "hide show panel masquer afficher barre latérale";
    TOGGLE_TOOLBAR = "toggle-toolbar", View, ["Cmd+Shift+E", "Ctrl+Shift+E"],
        "hide show address bar masquer afficher barre adresse outils";
    FULL_SCREEN = "full-screen", View, ["Ctrl+Cmd+F", "F11"],
        "fullscreen maximise maximize plein écran agrandir";

    NEW_WINDOW = "new-window", Windows, ["Cmd+N", "Ctrl+N"],
        "open ouvrir nouvelle fenêtre";
    NEW_PRIVATE_WINDOW = "new-private-window", Windows, ["Cmd+Shift+N", "Ctrl+Shift+N"],
        "incognito secret ouvrir nouvelle fenêtre privée";
    NEW_MINI_WINDOW = "new-mini-window", Windows, ["Cmd+Alt+N", "Ctrl+Alt+N"],
        "small quick petite rapide ouvrir nouvelle fenêtre";
    MOVE_TO_SPACE = "move-to-space", Windows, ["Cmd+Alt+O", "Ctrl+Alt+O"],
        "mini window keep tab garder déplacer mini fenêtre onglet espace";
    MINIMIZE_WINDOW = "minimize-window", Windows, ["Cmd+M", ""],
        "minimise hide dock réduire masquer fenêtre";
    CLOSE_WINDOW = "close-window", Windows, ["Cmd+Shift+W", "Ctrl+Shift+W"],
        "fermer fenêtre";
    PROMOTE_PREVIEW = "promote-preview", Windows, ["Cmd+O", "Ctrl+O"],
        "open as tab keep aperçu ouvrir garder onglet";
    CLOSE_PREVIEW = "close-preview", Windows, ["", ""],
        "dismiss aperçu fermer" hidden;

    LIBRARY = "library", Library, ["Cmd+Shift+Y", "Ctrl+Shift+Y"],
        "everything bibliothèque tout";
    HISTORY = "history", Library, ["Cmd+Y", "Ctrl+H"],
        "visited pages historique visites";
    DOWNLOADS = "downloads", Library, ["Cmd+J", "Ctrl+J"],
        "files saved téléchargements fichiers";
    ARCHIVE = "archive", Library, ["Cmd+Shift+A", "Ctrl+Shift+A"],
        "closed old tabs archives onglets fermés anciens";
    NEW_BOARD = "new-board", Library, ["", ""],
        "canvas draw whiteboard dessin tableau nouveau créer";
    NEW_NOTE = "new-note", Library, ["", ""],
        "markdown text write texte écrire nouvelle créer";

    SETTINGS = "settings", Application, ["Cmd+,", "Ctrl+,"],
        "preferences options configuration réglages préférences paramètres";
    CLEAR_BROWSING_DATA = "clear-browsing-data", Application,
        ["Cmd+Shift+Backspace", "Ctrl+Shift+Delete"],
        "history cookies cache privacy delete effacer historique données confidentialité";
    IMPORT_DATA = "import-data", Application, ["", ""],
        "bookmarks history other browser importer favoris marque-pages historique autre navigateur";
    SET_DEFAULT_BROWSER = "set-default-browser", Application, ["", ""],
        "links system choisir navigateur défaut liens système";
    QUIT = "quit", Application, ["Cmd+Q", "Ctrl+Q"],
        "exit leave quitter fermer sortir";
}
