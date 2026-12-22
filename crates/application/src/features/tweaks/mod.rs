//! Restyling of sites by the user.

mod editing;
mod picking;
mod sharing;

pub(crate) use editing::worth_saving;

use crate::core::Context;
use crate::ports::engine::EngineEvent;
use crate::reply::Reply;
use crate::state::{State, Window};
use solstice_domain::ids::{TabId, TweakId, WindowId};
use solstice_domain::tweaks::{ImportedTweak, Tweak};

#[derive(Clone, Debug, PartialEq)]
pub enum TweakCommand {
    /// Opens the editor on the tweak of the site of a tab, creating it if needed.
    Edit(TabId),
    /// Another tweak for the site of a tab.
    Add(TabId),
    /// Opens the editor on a tweak, on the current page if it is about its site, otherwise on a
    /// new tab of its site.
    EditTweak(TweakId),
    Close,
    ShowPanel(TweakPanel),
    /// Applied at once.
    Update(Box<Tweak>),
    /// Keeps what is typed aside: half a script must not run in the page.
    WriteScript(String),
    /// Applies the script typed so far.
    RunScript,
    Toggle(TweakId),
    /// Gives every setting its neutral value back.
    Reset(TweakId),
    Delete(TweakId),
    /// Lets the user point at elements of the page to hide them, one after the other.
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
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TweakEditor {
    pub tweak: TweakId,
    pub tab: TabId,
    pub panel: TweakPanel,
    pub picking: bool,
    /// A script being typed, which does not run yet.
    pub script: Option<String>,
}

/// Tweaks received from someone, waiting for the user to look at them.
#[derive(Clone, Debug, PartialEq)]
pub struct TweakImport {
    /// Where the question is asked.
    pub window: WindowId,
    pub tweaks: Vec<ImportedTweak>,
}

impl State {
    pub fn tweak(&self, id: TweakId) -> Option<&Tweak> {
        self.tweaks.iter().find(|tweak| tweak.id == id)
    }

    /// The tweaks written for the site of a tab, from the most general to the most specific,
    /// whether they are on or not.
    pub fn tweaks_of(&self, tab: TabId) -> Vec<&Tweak> {
        editing::site_of(self, tab).map_or_else(Vec::new, |host| editing::written_for(self, &host))
    }

    /// The editor on screen: it only shows beside its page.
    pub fn tweak_editor<'w>(&self, window: &'w Window) -> Option<&'w TweakEditor> {
        let editor = window.tweak_editor.as_ref()?;
        (self.tweak(editor.tweak).is_some() && self.active_panes(window).contains(&editor.tab))
            .then_some(editor)
    }
}

pub(crate) fn handle(ctx: &mut Context<'_>, command: TweakCommand) {
    match command {
        TweakCommand::Edit(tab) => editing::edit(ctx, tab),
        TweakCommand::Add(tab) => editing::add(ctx, tab),
        TweakCommand::EditTweak(tweak) => editing::edit_tweak(ctx, tweak),
        TweakCommand::Close => editing::close(ctx),
        TweakCommand::ShowPanel(panel) => editing::show_panel(ctx, panel),
        TweakCommand::Update(tweak) => editing::update(ctx, *tweak),
        TweakCommand::WriteScript(script) => editing::write_script(ctx, script),
        TweakCommand::RunScript => editing::run_script(ctx),
        TweakCommand::Toggle(id) => {
            editing::change(ctx, id, |tweak| tweak.enabled = !tweak.enabled);
        }
        TweakCommand::Reset(id) => editing::reset(ctx, id),
        TweakCommand::Delete(id) => editing::delete(ctx, id),
        TweakCommand::StartPicking => picking::start(ctx),
        TweakCommand::StopPicking => picking::stop(ctx),
        TweakCommand::Unhide(selector) => picking::unhide(ctx, &selector),
        TweakCommand::Export(id) => sharing::export(ctx, id),
        TweakCommand::Import => sharing::import(ctx),
        TweakCommand::AcceptImport { with_scripts } => sharing::accept(ctx, with_scripts),
        TweakCommand::CancelImport => ctx.state.tweak_import = None,
    }
}

pub(crate) fn on_engine(ctx: &mut Context<'_>, fact: &EngineEvent) {
    match fact {
        EngineEvent::ElementPicked { tab, selector } => {
            picking::picked(ctx, *tab, selector.as_deref());
        }
        // The picker leaves with the document it was in.
        EngineEvent::Navigated {
            tab,
            in_page: false,
            ..
        } => picking::interrupted(ctx, *tab),
        EngineEvent::Closed { tab } => editing::tab_closed(ctx, *tab),
        _ => {}
    }
}

pub(crate) fn on_reply(ctx: &mut Context<'_>, reply: Reply) {
    sharing::receive(ctx, reply);
}
