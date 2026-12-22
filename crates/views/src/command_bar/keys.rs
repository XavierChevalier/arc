//! What the keys held with Enter, or with a click, change.

use crate::view::View;
use solstice_application::Command;
use solstice_application::features::command_bar::CommandBarCommand;
use solstice_domain::page::Disposition;
use solstice_domain::shortcuts::{Platform, Shortcut};
use solstice_ui::prelude::*;

pub(super) fn command_of(index: Option<usize>, disposition: Disposition) -> Command {
    CommandBarCommand::Submit { index, disposition }.into()
}

/// The modifiers of the system in use.
#[derive(Clone, Copy)]
pub(super) struct Held {
    platform: Platform,
}

impl Held {
    pub(super) const fn of(view: &View<'_>) -> Self {
        Self {
            platform: view.state.environment.platform,
        }
    }

    const fn primary(self) -> Modifiers {
        match self.platform {
            Platform::MacOs => Modifiers::META,
            Platform::Linux => Modifiers::CONTROL,
        }
    }

    /// Enter with a modifier, and where it opens the row.
    pub(super) fn dispositions(self) -> [((Modifiers, Key), Disposition); 3] {
        [
            (self.primary(), Disposition::BackgroundTab),
            (Modifiers::SHIFT, Disposition::Split),
            (Modifiers::ALT, Disposition::NewTab),
        ]
        .map(|(held, disposition)| ((held, Key::Enter), disposition))
    }

    /// The same, for a click.
    pub(super) fn clicked(self, held: Modifiers, usual: Disposition) -> Disposition {
        self.dispositions()
            .into_iter()
            .find(|((modifiers, _), _)| *modifiers == held)
            .map_or(usual, |(_, disposition)| disposition)
    }
}

/// How a key is written on the system in use, from its name in the settings.
pub(super) fn cap(view: &View<'_>, keys: &str) -> String {
    let platform = view.state.environment.platform;
    let shortcut = Shortcut::parse(keys, platform);
    shortcut.map_or_else(|_| keys.to_owned(), |keys| view.words.keys(keys, platform))
}
