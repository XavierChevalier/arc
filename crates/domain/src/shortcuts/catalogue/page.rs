//! The page on screen: navigation, search, zoom, output, media.

use super::actions;

actions! {
    BACK = "back", Page, ["Cmd+[", "Alt+Left"],
        "history previous précédent retour page";
    FORWARD = "forward", Page, ["Cmd+]", "Alt+Right"],
        "history next suivant avancer page";
    RELOAD = "reload", Page, ["Cmd+R", "Ctrl+R F5"],
        "refresh actualiser recharger rafraîchir page";
    HARD_RELOAD = "hard-reload", Page, ["Cmd+Shift+R", "Ctrl+Shift+R Ctrl+F5 Shift+F5"],
        "refresh ignore cache force actualiser recharger forcer sans page";
    STOP = "stop", Page, ["Cmd+.", ""],
        "cancel loading arrêter annuler chargement" hidden;
    FIND = "find", Page, ["Cmd+F", "Ctrl+F"],
        "search text chercher rechercher texte page";
    FIND_NEXT = "find-next", Page, ["Cmd+G", "Ctrl+G F3"],
        "search again suivant résultat" hidden;
    FIND_PREVIOUS = "find-previous", Page, ["Cmd+Shift+G", "Ctrl+Shift+G Shift+F3"],
        "search again précédent résultat" hidden;
    ZOOM_IN = "zoom-in", Page, ["Cmd+Plus", "Ctrl+Plus"],
        "larger bigger agrandir grossir taille";
    ZOOM_OUT = "zoom-out", Page, ["Cmd+Minus", "Ctrl+Minus"],
        "smaller réduire rétrécir taille";
    ZOOM_RESET = "zoom-reset", Page, ["Cmd+0", "Ctrl+0"],
        "actual size normal 100 taille réelle";
    PRINT = "print", Page, ["Cmd+P", "Ctrl+P"],
        "paper imprimer papier";
    SAVE_PDF = "save-pdf", Page, ["", ""],
        "export document enregistrer exporter";
    CAPTURE = "capture", Page, ["Cmd+Shift+S", "Ctrl+Shift+S"],
        "screenshot picture image photo copie capture écran";
    CAPTURE_FULL_PAGE = "capture-full-page", Page, ["", ""],
        "screenshot picture whole image photo copie capture écran entière complète";
    VIEW_SOURCE = "view-source", Page, ["Cmd+Alt+U", "Ctrl+U"],
        "html code afficher source";
    DEVELOPER_TOOLS = "developer-tools", Page, ["Cmd+Alt+I", "Ctrl+Shift+I F12"],
        "inspect console debug devtools inspecter développeur outils";
    TOGGLE_MUTE = "toggle-mute", Page, ["Cmd+Shift+M", "Ctrl+Shift+M"],
        "sound audio silence volume son couper rétablir muet";
    TOGGLE_PLAYBACK = "toggle-playback", Page, ["", ""],
        "play pause media music video lecture musique vidéo média";
    MINI_PLAYER = "mini-player", Page, ["Cmd+Alt+V", "Ctrl+Alt+V"],
        "picture in picture pip video floating lecteur vidéo flottant incrustation";

    NEW_TWEAK = "new-tweak", Tweaks, ["", ""],
        "restyle css javascript hide element colours fonts retouche style masquer couleurs polices site";
    TOGGLE_TWEAK = "toggle-tweak", Tweaks, ["", ""],
        "restyle enable disable retouche style activer désactiver site";
}
