//! Links from other applications, and the rules that sort them.

use crate::words::{Words, words};
use solstice_domain::routing::{MatchKind, PatternError};
use std::borrow::Cow;

impl Words {
    /// What a rule looks for, before its pattern.
    pub fn rule_condition(self, kind: MatchKind) -> Cow<'static, str> {
        match kind {
            MatchKind::Host => self.settings_rule_host(),
            MatchKind::Contains => self.settings_rule_contains(),
            MatchKind::Prefix => self.settings_rule_prefix(),
            MatchKind::Regex => self.settings_rule_regex(),
        }
    }

    /// What to write as a pattern.
    pub fn rule_advice(self, kind: MatchKind) -> Cow<'static, str> {
        match kind {
            MatchKind::Host => self.settings_rule_host_hint(),
            MatchKind::Contains => self.settings_rule_contains_hint(),
            MatchKind::Prefix => self.settings_rule_prefix_hint(),
            MatchKind::Regex => self.settings_rule_regex_hint(),
        }
    }

    pub fn rule_problem(self, problem: &PatternError) -> Cow<'static, str> {
        match problem {
            PatternError::Empty => self.settings_rule_empty(),
            PatternError::TooLong => self.settings_rule_too_long(),
            PatternError::NotAHost => self.settings_not_a_site(),
            PatternError::TooComplex => self.settings_rule_too_complex(),
            PatternError::Syntax(_) => self.settings_rule_syntax(),
        }
    }
}

words! {
    settings_opening => "Opening links" | "Ouverture des liens";
    settings_external => "Links from other applications" | "Liens des autres applications";
    settings_external_hint =>
        "A small window shows one page without disturbing your tabs."
        | "Une petite fenêtre montre une page sans déranger vos onglets.";
    settings_external_mini => "Small window" | "Petite fenêtre";
    settings_external_space => "Current space" | "Espace en cours";
    settings_preview => "Preview the links of pinned tabs" | "Voir en aperçu les liens des onglets épinglés";
    settings_preview_hint =>
        "Those that lead to another site float above the tab, which stays where it is."
        | "Ceux qui mènent à un autre site flottent au-dessus de l’onglet, qui reste où il est.";

    settings_rules => "Rules" | "Règles";
    settings_rules_hint =>
        "They sort the links that come from other applications. The first rule that matches wins."
        | "Elles trient les liens venus des autres applications. La première règle qui convient l’emporte.";
    settings_no_rule => "No rule yet" | "Aucune règle pour l’instant";
    settings_no_rule_hint =>
        "For instance, send the links of your office to the space where you work."
        | "Par exemple, envoyez les liens de votre bureau dans l’espace où vous travaillez.";
    settings_new_rule => "New rule" | "Nouvelle règle";
    settings_rule_active(pattern: &str) => "Use the rule for {pattern}" | "Utiliser la règle pour {pattern}";
    settings_rule_order(pattern: &str) => "Move the rule for {pattern}" | "Déplacer la règle pour {pattern}";

    settings_rule_when => "When" | "Quand";
    settings_rule_pattern => "What to look for" | "Ce qu’il faut chercher";
    settings_rule_open_in => "Open in" | "Ouvrir dans";
    settings_rule_host => "The site is" | "Le site est";
    settings_rule_contains => "The address contains" | "L’adresse contient";
    settings_rule_prefix => "The address starts with" | "L’adresse commence par";
    settings_rule_regex => "The address matches" | "L’adresse correspond à";
    settings_rule_host_hint =>
        "Its sub-domains count too: docs.example.com for example.com."
        | "Ses sous-domaines comptent aussi : docs.example.com pour example.com.";
    settings_rule_contains_hint =>
        "Capital letters make no difference."
        | "Les majuscules ne changent rien.";
    settings_rule_prefix_hint =>
        "Write it from the start, https:// included."
        | "Écrivez-la depuis le début, https:// compris.";
    settings_rule_regex_hint =>
        "A regular expression, for those who know them."
        | "Une expression régulière, pour qui les connaît.";

    settings_rule_ignored => "Ignored" | "Ignorée";
    settings_rule_space_gone =>
        "The space of this rule was deleted: its links open like the others."
        | "L’espace de cette règle a été supprimé : ses liens s’ouvrent comme les autres.";
    settings_space_deleted => "Deleted space" | "Espace supprimé";
    settings_rule_empty => "Write what to look for." | "Écrivez ce qu’il faut chercher.";
    settings_rule_too_long => "This is too long." | "C’est trop long.";
    settings_rule_too_complex => "This expression is too complex. Try a simpler one." | "Cette expression est trop complexe. Essayez plus simple.";
    settings_rule_syntax => "This expression cannot be read. Check its brackets and signs." | "Cette expression est illisible. Vérifiez ses parenthèses et ses signes.";
    settings_not_a_site => "This is not the name of a site." | "Ce n’est pas le nom d’un site.";
}
