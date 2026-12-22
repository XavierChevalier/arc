//! Tweaks and captures.

use super::words;

words! {
    /// Name of the editor beside the page.
    tweak_editor => "Tweak this site" | "Retoucher ce site";
    tweak_name => "Name of the tweak" | "Nom de la retouche";
    tweak_is_on => "Apply this tweak" | "Appliquer cette retouche";
    close_tweaks => "Close the editor" | "Fermer l’éditeur";
    /// Opens the list of the tweaks of the same site.
    tweaks_of(host: &str) => "Tweaks for {host}" | "Retouches de {host}";
    new_tweak_for(host: &str) => "New tweak for {host}" | "Nouvelle retouche pour {host}";
    tweak_part => "What to change" | "Que modifier";
    tweak_look => "Look" | "Aspect";
    tweak_hidden => "Hidden" | "Masqué";
    tweak_code => "Code" | "Code";

    tweak_colours => "Colours" | "Couleurs";
    tweak_tint => "Tint" | "Teinte";
    tweak_no_tint => "No tint" | "Sans teinte";
    tweak_hue => "Hue" | "Nuance";
    tweak_saturation => "Saturation" | "Saturation";
    tweak_brightness => "Brightness" | "Luminosité";
    tweak_contrast => "Contrast" | "Contraste";
    tweak_invert => "Invert colours" | "Inverser les couleurs";
    tint_ember => "Ember" | "Braise";
    tint_dawn => "Dawn" | "Aube";
    tint_tide => "Tide" | "Marée";
    tint_dusk => "Dusk" | "Crépuscule";
    tint_rose => "Rose" | "Rose";

    tweak_text => "Text" | "Texte";
    tweak_font => "Font" | "Police";
    tweak_size => "Size" | "Taille";
    tweak_case => "Case" | "Casse";
    font_of_site => "As on the site" | "Celle du site";
    font_sans => "Sans serif" | "Sans empattement";
    font_serif => "Serif" | "Avec empattements";
    font_mono => "Monospaced" | "Chasse fixe";
    font_rounded => "Rounded" | "Arrondie";
    case_of_site => "As on the site" | "Celle du site";
    case_upper => "UPPERCASE" | "MAJUSCULES";
    case_lower => "lowercase" | "minuscules";
    case_capitals => "First Letters" | "Premières Lettres";
    percentage(value: &str) => "{value}%" | "{value}\u{202f}%";

    hide_an_element => "Hide something" | "Masquer un élément";
    picking_title => "Point at what bothers you" | "Désignez ce qui vous gêne";
    picking_hint => "Click it in the page and it goes away. Press Escape when you are done."
        | "Un clic dans la page le fait disparaître. Appuyez sur Échap quand vous avez fini.";
    picking_done => "Done" | "Terminé";
    nothing_hidden => "Nothing is hidden" | "Rien n’est masqué";
    nothing_hidden_hint => "Banners, sidebars, comments: point at what you never want to see here again."
        | "Bannières, colonnes, commentaires\u{a0}: désignez ce que vous ne voulez plus voir ici.";
    show_again => "Show it again" | "Réafficher";

    style_sheet => "Style sheet" | "Feuille de style";
    style_sheet_hint => "Applies as you type." | "S’applique pendant la frappe.";
    style_sheet_example => "article { max-width: 40rem }" | "article { max-width: 40rem }";
    script => "Script" | "Script";
    script_hint => "Runs in every page of the site." | "S’exécute dans chaque page du site.";
    script_example => "document.querySelector(…)" | "document.querySelector(…)";
    run_script => "Run" | "Exécuter";

    reset_tweak => "Start over" | "Repartir de zéro";
    copy_tweak => "Copy to share" | "Copier pour partager";
    delete_tweak => "Delete" | "Supprimer";
    delete_tweak_question => "Delete this tweak?" | "Supprimer cette retouche\u{202f}?";
    delete_tweak_hint(host: &str) => "{host} goes back to its own look." | "{host} retrouvera son apparence d’origine.";

    /// Someone shared a tweak.
    add_tweaks_title(count: usize) => "Add {count} tweaks?" | "Ajouter {count} retouches\u{202f}?";
    add_tweak_title => "Add this tweak?" | "Ajouter cette retouche\u{202f}?";
    tweak_has_script => "It comes with a script" | "Elle contient un script";
    tweak_script_warning(host: &str) => "A script can read and change everything you do on {host}. Only run it if you trust who wrote it."
        | "Un script peut lire et modifier tout ce que vous faites sur {host}. Ne l’exécutez que si vous faites confiance à son auteur.";
    tweak_remote_warning => "It loads files from the web, whose owner will know when you visit the site."
        | "Elle charge des fichiers du Web\u{a0}: leur propriétaire saura quand vous visitez le site.";
    dont_add => "Cancel" | "Annuler";
    add_tweaks => "Add" | "Ajouter";
    add_without_scripts => "Add without the script" | "Ajouter sans le script";
    add_with_scripts => "Add and run the script" | "Ajouter et exécuter le script";

    no_tweaks => "No tweaks yet" | "Pas encore de retouche";
    tweaks_explained =>
        "Change the colours and the text of a site, or hide what bothers you. Start from the site itself, with “New tweak for this site”."
        | "Changez les couleurs et le texte d’un site, ou masquez ce qui vous gêne. Commencez depuis le site, avec «\u{a0}Nouvelle retouche pour ce site\u{a0}».";
    paste_tweak => "Paste a tweak" | "Coller une retouche";
    paste_tweak_hint => "Adds the tweak you copied. You see what it does first."
        | "Ajoute la retouche que vous avez copiée. Vous voyez d’abord ce qu’elle fait.";
    edit_tweak(name: &str) => "Edit {name}" | "Modifier {name}";
    tweak_applies(name: &str) => "Apply {name}" | "Appliquer {name}";
    changes_colours => "colours" | "couleurs";
    changes_letters => "text" | "texte";
    hides_one => "1 hidden element" | "1 élément masqué";
    hides_many(count: usize) => "{count} hidden elements" | "{count} éléments masqués";
    has_styles => "style sheet" | "feuille de style";
    has_script => "script" | "script";
    changes_nothing => "nothing changed yet" | "rien de modifié pour l’instant";
}
