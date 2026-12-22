//! Restyling of sites by the user.

use crate::core::Context;
use crate::ports::engine::EngineEvent;
use crate::reply::Reply;
use solstice_domain::ids::{TabId, TweakId};
use solstice_domain::tweaks::{ImportedTweak, Tweak};

#[derive(Clone, Debug, PartialEq)]
pub enum TweakCommand {
    /// Opens the editor on the tweak of the site of a tab, creating it if needed.
    Edit(TabId),
    /// Opens the editor on a tweak from the library, on a new tab of its site.
    EditTweak(TweakId),
    Close,
    ShowPanel(TweakPanel),
    /// Applied at once.
    Update(Box<Tweak>),
    Toggle(TweakId),
    /// Gives every setting its neutral value back.
    Reset(TweakId),
    Delete(TweakId),
    /// Lets the user point at an element of the page to hide it.
    StartPicking,
    StopPicking,
    Unhide(String),
    /// Copies the tweak as text to share.
    Export(TweakId),
    /// Reads tweaks from the clipboard.
    Import,
    /// Adds what was read. `with_scripts` when the user accepts to run the scripts.
    AcceptImport {
        with_scripts: bool,
    },
    CancelImport,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TweakPanel {
    #[default]
    Look,
    Hidden,
    Code,
}

/// The editor beside a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TweakEditor {
    pub tweak: TweakId,
    pub tab: TabId,
    pub panel: TweakPanel,
    pub picking: bool,
}

/// Tweaks received from someone, waiting for the user to look at them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TweakImport {
    pub tweaks: Vec<ImportedTweak>,
}

pub(crate) fn handle(ctx: &mut Context<'_>, command: TweakCommand) {
    let _ = (ctx, command);
}

pub(crate) fn on_engine(ctx: &mut Context<'_>, fact: &EngineEvent) {
    let _ = (ctx, fact);
}

pub(crate) fn on_reply(ctx: &mut Context<'_>, reply: Reply) {
    let _ = (ctx, reply);
}
