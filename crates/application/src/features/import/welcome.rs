//! The welcome page of the first launch.

use super::{ImportCommand, WelcomeCommand, WelcomeStep};
use crate::core::Context;
use crate::features::{sidebar, tabs};
use crate::internal_page::InternalPage;
use solstice_domain::ids::TabId;

const STEPS: [WelcomeStep; 5] = [
    WelcomeStep::Hello,
    WelcomeStep::Colors,
    WelcomeStep::Import,
    WelcomeStep::Privacy,
    WelcomeStep::Ready,
];

pub(crate) fn show_welcome(ctx: &mut Context<'_>) {
    tabs::show_internal(ctx, InternalPage::Welcome);
}

pub(super) fn handle(ctx: &mut Context<'_>, command: WelcomeCommand) {
    match command {
        WelcomeCommand::Next => go(ctx, 1),
        WelcomeCommand::Back => go(ctx, -1),
        WelcomeCommand::Finish => finish(ctx),
    }
}

fn go(ctx: &mut Context<'_>, by: isize) {
    let current = STEPS.iter().position(|step| *step == ctx.state.welcome);
    let step = current
        .and_then(|at| at.checked_add_signed(by))
        .and_then(|at| STEPS.get(at));
    let Some(step) = step else {
        return;
    };
    ctx.state.welcome = *step;
    if *step == WelcomeStep::Import && ctx.state.import.sources.is_none() {
        ctx.run(ImportCommand::LookForBrowsers);
    }
}

/// The page leaves without a trace: nobody looks for it in the archive.
fn finish(ctx: &mut Context<'_>) {
    ctx.state.welcome = WelcomeStep::Ready;
    let is_welcome = |url: &str| InternalPage::parse(url) == Some(InternalPage::Welcome);
    let tabs = ctx.state.workspace.tabs();
    let pages: Vec<TabId> = tabs
        .filter(|tab| is_welcome(&tab.url))
        .map(|tab| tab.id)
        .collect();
    for tab in &pages {
        // Each one was just found.
        let _ = ctx.state.workspace.remove(*tab);
    }
    sidebar::tabs_left(ctx, &pages);
}
