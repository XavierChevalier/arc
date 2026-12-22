//! Search engines.

use crate::words::{Words, words};
use solstice_domain::settings::{EngineError, TemplateError};
use std::borrow::Cow;

impl Words {
    /// What is wrong in the form of an engine, and what to do.
    pub fn engine_problem(self, problem: &EngineError) -> Cow<'static, str> {
        match problem {
            EngineError::MissingName => self.settings_engine_no_name(),
            EngineError::MissingKeyword => self.settings_engine_no_keyword(),
            EngineError::KeywordWithSpaces => self.settings_engine_keyword_spaces(),
            EngineError::KeywordTaken { engine } => self.settings_engine_keyword_taken(engine),
            EngineError::SearchAddress(problem) | EngineError::SuggestAddress(problem) => {
                match problem {
                    TemplateError::MissingQuery => self.settings_engine_no_mark(),
                    TemplateError::NotAnAddress => self.settings_engine_no_address(),
                }
            }
        }
    }
}

words! {
    settings_command_bar => "Command bar" | "Barre de commande";
    settings_search_with => "Search with" | "Rechercher avec";
    settings_search_with_hint =>
        "For whatever you type that is not an address."
        | "Pour tout ce que vous saisissez et qui n’est pas une adresse.";
    settings_suggestions => "Suggest searches as you type" | "Suggérer des recherches pendant la saisie";
    settings_suggestions_hint(engine: &str) =>
        "What you type is sent to {engine} letter after letter, except in private windows."
        | "Ce que vous saisissez est envoyé à {engine} au fur et à mesure, sauf dans les fenêtres privées.";
    settings_suggestions_none(engine: &str) =>
        "{engine} makes no suggestions: nothing is sent before you press Enter."
        | "{engine} ne fait pas de suggestions : rien n’est envoyé avant que vous appuyiez sur Entrée.";

    settings_engines => "Search engines" | "Moteurs de recherche";
    settings_engines_hint =>
        "Type a keyword in the command bar, then press Tab, to search there directly."
        | "Saisissez un mot-clé dans la barre de commande, puis appuyez sur Tab pour chercher directement là.";
    settings_new_engine => "New engine" | "Nouveau moteur";
    settings_engine_is_default => "Default" | "Par défaut";
    settings_engine_use => "Use by default" | "Utiliser par défaut";
    settings_engine_edit => "Edit" | "Modifier";
    settings_engine_remove => "Remove" | "Supprimer";
    settings_engine_keyword_of(engine: &str) => "Keyword of {engine}" | "Mot-clé de {engine}";

    settings_engine_name => "Name" | "Nom";
    settings_engine_name_example => "Library catalogue" | "Catalogue de la bibliothèque";
    settings_engine_keyword => "Keyword" | "Mot-clé";
    settings_engine_address => "Search address" | "Adresse de recherche";
    settings_engine_address_hint =>
        "%s stands for the words you search."
        | "%s prend la place des mots cherchés.";
    settings_engine_suggestions => "Address of suggestions (optional)" | "Adresse des suggestions (facultatif)";

    settings_engine_no_name => "Give it a name." | "Donnez-lui un nom.";
    settings_engine_no_keyword => "Choose a short word." | "Choisissez un mot court.";
    settings_engine_keyword_spaces => "A keyword is a single word." | "Un mot-clé ne contient pas d’espace.";
    settings_engine_keyword_taken(engine: &str) => "{engine} already uses this keyword." | "{engine} utilise déjà ce mot-clé.";
    settings_engine_no_mark => "Write %s where the words you search go." | "Écrivez %s à la place des mots cherchés.";
    settings_engine_no_address => "This is not the address of a site." | "Ce n’est pas l’adresse d’un site.";
}
