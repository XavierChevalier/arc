//! Labels of the actions.

use super::Words;
use solstice_application::ports::vocabulary::Language;
use std::borrow::Cow;

/// The key given by the domain, the English label, the French one.
type Label = (&'static str, &'static str, &'static str);

impl Words {
    /// The label of an action, from its key in the catalogue of the domain.
    pub fn action(self, label_key: &str, number: Option<u8>) -> Cow<'static, str> {
        let known = LABELS.iter().find(|(key, ..)| *key == label_key);
        let Some((_, english, french)) = known else {
            // The test below keeps this from happening for the actions of the catalogue.
            return Cow::Owned(label_key.to_owned());
        };
        let label = match self.language() {
            Language::English => *english,
            Language::French => *french,
        };
        match number {
            Some(number) => Cow::Owned(label.replace("{number}", &number.to_string())),
            None => Cow::Borrowed(label),
        }
    }
}

#[rustfmt::skip]
const LABELS: &[Label] = &[
    ("action.new-tab", "New tab", "Nouvel onglet"),
    ("action.close-tab", "Close tab", "Fermer l’onglet"),
    ("action.reopen-tab", "Reopen closed tab", "Rouvrir l’onglet fermé"),
    ("action.toggle-pin", "Pin or unpin tab", "Épingler ou détacher l’onglet"),
    ("action.toggle-favorite", "Add to or remove from favourites", "Ajouter aux favoris ou l’en retirer"),
    ("action.duplicate-tab", "Duplicate tab", "Dupliquer l’onglet"),
    ("action.rename-tab", "Rename tab", "Renommer l’onglet"),
    ("action.return-home", "Return to the pinned page", "Revenir à la page épinglée"),
    ("action.copy-address", "Copy address", "Copier l’adresse"),
    ("action.copy-clean-address", "Copy address without trackers", "Copier l’adresse sans pisteurs"),
    ("action.copy-address-as-markdown", "Copy address as Markdown", "Copier l’adresse en Markdown"),
    ("action.next-tab", "Next tab", "Onglet suivant"),
    ("action.previous-tab", "Previous tab", "Onglet précédent"),
    ("action.switch-tab", "Switch to the last tab used", "Passer au dernier onglet utilisé"),
    ("action.switch-tab-back", "Switch back through tabs", "Parcourir les onglets récents à rebours"),
    ("action.move-tab-up", "Move tab up", "Monter l’onglet"),
    ("action.move-tab-down", "Move tab down", "Descendre l’onglet"),
    ("action.clear-today", "Clear today’s tabs", "Ranger les onglets du jour"),
    ("action.tidy-titles", "Shorten tab titles", "Raccourcir les titres des onglets"),
    ("action.split-right", "Split to the right", "Scinder à droite"),
    ("action.split-below", "Split below", "Scinder en dessous"),
    ("action.focus-next-pane", "Next pane or sidebar", "Volet suivant ou barre latérale"),
    ("action.focus-previous-pane", "Previous pane or sidebar", "Volet précédent ou barre latérale"),
    ("action.close-pane", "Close pane", "Fermer le volet"),
    ("action.separate-split", "Separate panes", "Séparer les volets"),
    ("action.go-to-tab", "Go to tab {number}", "Aller à l’onglet {number}"),
    ("action.new-space", "New space", "Nouvel espace"),
    ("action.edit-space", "Edit space…", "Modifier l’espace…"),
    ("action.delete-space", "Delete space…", "Supprimer l’espace…"),
    ("action.next-space", "Next space", "Espace suivant"),
    ("action.previous-space", "Previous space", "Espace précédent"),
    ("action.new-folder", "New folder", "Nouveau dossier"),
    ("action.new-live-folder", "New live folder…", "Nouveau dossier vivant…"),
    ("action.go-to-space", "Go to space {number}", "Aller à l’espace {number}"),
    ("action.back", "Back", "Page précédente"),
    ("action.forward", "Forward", "Page suivante"),
    ("action.reload", "Reload", "Actualiser"),
    ("action.hard-reload", "Reload everything", "Tout actualiser"),
    ("action.stop", "Stop loading", "Arrêter le chargement"),
    ("action.find", "Find in page", "Rechercher dans la page"),
    ("action.find-next", "Next match", "Résultat suivant"),
    ("action.find-previous", "Previous match", "Résultat précédent"),
    ("action.zoom-in", "Zoom in", "Agrandir"),
    ("action.zoom-out", "Zoom out", "Réduire"),
    ("action.zoom-reset", "Actual size", "Taille réelle"),
    ("action.print", "Print…", "Imprimer…"),
    ("action.save-pdf", "Save as PDF…", "Enregistrer en PDF…"),
    ("action.capture", "Capture an area", "Capturer une zone"),
    ("action.capture-full-page", "Capture the whole page", "Capturer toute la page"),
    ("action.view-source", "View source", "Afficher le code source"),
    ("action.developer-tools", "Developer tools", "Outils de développement"),
    ("action.toggle-mute", "Mute or unmute tab", "Couper ou rétablir le son"),
    ("action.toggle-playback", "Play or pause", "Lecture ou pause"),
    ("action.mini-player", "Float the video", "Détacher la vidéo"),
    ("action.new-tweak", "New tweak for this site", "Nouvelle retouche pour ce site"),
    ("action.toggle-tweak", "Turn tweaks on or off for this site", "Activer ou suspendre les retouches de ce site"),
    ("action.edit-address", "Edit address", "Modifier l’adresse"),
    ("action.show-actions", "Show all actions", "Afficher toutes les actions"),
    ("action.toggle-sidebar", "Show or hide the sidebar", "Afficher ou masquer la barre latérale"),
    ("action.toggle-toolbar", "Show or hide the toolbar", "Afficher ou masquer la barre d’outils"),
    ("action.full-screen", "Full screen", "Plein écran"),
    ("action.new-window", "New window", "Nouvelle fenêtre"),
    ("action.new-private-window", "New private window", "Nouvelle fenêtre privée"),
    ("action.new-mini-window", "New mini window", "Nouvelle mini-fenêtre"),
    ("action.move-to-space", "Keep this page in a space", "Garder cette page dans un espace"),
    ("action.minimize-window", "Minimize", "Réduire la fenêtre"),
    ("action.close-window", "Close window", "Fermer la fenêtre"),
    ("action.promote-preview", "Keep the preview as a tab", "Garder l’aperçu comme onglet"),
    ("action.close-preview", "Close the preview", "Fermer l’aperçu"),
    ("action.library", "Library", "Bibliothèque"),
    ("action.history", "History", "Historique"),
    ("action.downloads", "Downloads", "Téléchargements"),
    ("action.archive", "Archived tabs", "Onglets archivés"),
    ("action.new-board", "New board", "Nouveau tableau"),
    ("action.new-note", "New note", "Nouvelle note"),
    ("action.settings", "Settings", "Réglages"),
    ("action.clear-browsing-data", "Clear browsing data…", "Effacer les données de navigation…"),
    ("action.import-data", "Import from another browser…", "Importer depuis un autre navigateur…"),
    ("action.set-default-browser", "Make Solstice the default browser", "Faire de Solstice le navigateur par défaut"),
    ("action.quit", "Quit Solstice", "Quitter Solstice"),
];

#[cfg(test)]
mod tests {
    use super::*;
    use solstice_domain::shortcuts::catalogue;
    use std::collections::BTreeSet;

    const LANGUAGES: [Language; 2] = [Language::English, Language::French];

    #[test]
    fn every_action_has_a_label_and_every_label_has_an_action() {
        let wanted: BTreeSet<_> = catalogue().map(|action| action.label_key).collect();
        let written: BTreeSet<_> = LABELS.iter().map(|(key, ..)| *key).collect();
        assert_eq!(written, wanted);
        assert_eq!(LABELS.len(), wanted.len(), "a label is written twice");
    }

    #[test]
    fn two_actions_never_read_the_same() {
        for language in LANGUAGES {
            let words = Words::new(language);
            let mut seen = BTreeSet::new();
            for action in catalogue() {
                let label = words.action(action.label_key, action.number);
                assert!(!label.contains('{'), "{label} lacks its number");
                assert!(seen.insert(label.clone()), "{label} names two actions");
            }
        }
    }

    #[test]
    fn labels_are_in_the_language_of_the_interface() {
        let label = |language| Words::new(language).action("action.go-to-tab", Some(3));
        assert_eq!(label(Language::English), "Go to tab 3");
        assert_eq!(label(Language::French), "Aller à l’onglet 3");
    }
}
