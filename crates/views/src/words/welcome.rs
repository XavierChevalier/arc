//! The first launch.

use super::words;

words! {
    welcome_progress(step: usize, count: usize) => "Step {step} of {count}" | "Étape {step} sur {count}";
    welcome_start => "Let’s go" | "C’est parti";
    welcome_skip => "Skip" | "Passer";
    welcome_next => "Continue" | "Continuer";
    welcome_back => "Back" | "Retour";
    welcome_finish => "Start browsing" | "Commencer à naviguer";

    welcome_hello => "Welcome to Solstice" | "Bienvenue dans Solstice";
    welcome_hello_note =>
        "Your tabs at the side, the page in the light, and a sky for each part of your life. One minute is enough to make it yours."
        | "Vos onglets sur le côté, la page en pleine lumière, et un ciel pour chaque partie de votre vie. Une minute suffit pour vous y sentir chez vous.";

    welcome_colors => "Choose your first sky" | "Choisissez votre premier ciel";
    welcome_colors_note =>
        "The whole window takes its light. Each space you create will have its own."
        | "Toute la fenêtre prend sa lumière. Chaque espace que vous créerez aura le sien.";

    welcome_import => "Bring what matters" | "Emportez l’essentiel";
    welcome_import_note =>
        "Your bookmarks can follow you. It can also wait: this is in the settings."
        | "Vos signets peuvent vous suivre. Cela peut aussi attendre : tout est dans les réglages.";

    welcome_privacy => "What sites may know" | "Ce que les sites peuvent savoir";
    welcome_privacy_note =>
        "Solstice itself sends nothing to anyone: no account, no statistics. For the sites you visit, you decide."
        | "Solstice n’envoie rien à personne : ni compte, ni statistiques. Pour les sites que vous visitez, c’est vous qui décidez.";

    welcome_ready => "The day is yours" | "La journée est à vous";
    welcome_ready_note => "Three things worth knowing before you go." | "Trois choses à savoir avant de partir.";
    welcome_go_anywhere => "Search, open an address, find a tab" | "Chercher, ouvrir une adresse, retrouver un onglet";
    welcome_go_anywhere_note => "Everything starts in the same bar." | "Tout commence dans la même barre.";
    welcome_find_actions => "Do anything by its name" | "Tout faire en tapant son nom";
    welcome_find_actions_note =>
        "Split the window, capture a page, change a setting."
        | "Scinder la fenêtre, capturer une page, changer un réglage.";
    welcome_only_the_page => "Keep only the page" | "Ne garder que la page";
    welcome_only_the_page_note =>
        "The sidebar slides away, and comes back when the pointer touches the edge."
        | "La barre latérale s’efface, et revient quand le pointeur touche le bord.";
    welcome_default => "Open the links of other applications here" | "Ouvrir ici les liens des autres applications";
}
