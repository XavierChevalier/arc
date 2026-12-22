//! The accounts saved for the site on screen. Its login form is filled with one of them by itself;
//! any other is for the user to choose.

use crate::Element;
use crate::library::parts::origin_name;
use crate::view::View;
use solstice_application::Command;
use solstice_application::features::passwords::{PasswordCommand, suggestions};
use solstice_domain::credentials::{CredentialMatch, MatchLevel};
use solstice_domain::ids::TabId;
use solstice_ui::controls::{MenuItem, menu};
use std::borrow::Cow;

type Words = Cow<'static, str>;

/// Never empty.
pub(crate) struct Accounts {
    heading: Words,
    choices: Vec<(Words, Command)>,
}

impl Accounts {
    /// `None` on a page that has no login form, or for which nothing is saved.
    pub(crate) fn of(view: &View<'_>, tab: TabId) -> Option<Self> {
        let known = suggestions(view.state, tab);
        let choices: Vec<_> = known
            .iter()
            .map(|known| {
                let credential = known.credential.id;
                let fill = PasswordCommand::Fill { tab, credential };
                (name(view, known), fill.into())
            })
            .collect();
        (!choices.is_empty()).then(|| Self {
            heading: view.words.account_fill_with(),
            choices,
        })
    }

    pub(crate) fn items(&self) -> Vec<MenuItem<Command>> {
        let heading = MenuItem::heading(self.heading.clone());
        let choices = self.choices.iter().cloned();
        let choices = choices.map(|(name, fill)| MenuItem::new(name, fill).icon("key"));
        std::iter::once(heading).chain(choices).collect()
    }

    /// Lists them under a button.
    pub(crate) fn under(self, view: &View<'_>, button: Element) -> Element {
        let tokens = *view.tokens();
        button.popup(move || menu(&tokens, self.items()))
    }
}

/// An account of a neighbour says where it is from: sub-domains may belong to other people.
fn name(view: &View<'_>, known: &CredentialMatch<'_>) -> Words {
    let credential = known.credential;
    let name = if credential.username.is_empty() {
        view.words.vault_no_name()
    } else {
        credential.username.clone().into()
    };
    match known.level {
        MatchLevel::Exact => name,
        MatchLevel::SameSite => {
            let site = origin_name(&credential.origin);
            view.words.account_elsewhere(&name, &site)
        }
    }
}
