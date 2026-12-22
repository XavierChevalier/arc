//! Ending the browser, or its last window: the pages that would lose something are asked first.
//!
//! A page that agrees is gone at once, and only its address would come back. So the page under the
//! eyes of the user is asked alone, before those of the other tabs, then those that no tab holds.
//! The answers of the user are kept until every page has theirs: whoever changes their mind at the
//! last question loses nothing of what the first ones were about.

use super::choosing::{raise, stand_by};
use super::lifecycle::{open, remove};
use crate::core::Context;
use crate::effect::Effect;
use crate::features::prompts::{self, Departure, PageQuestion};
use crate::features::tabs::{self, Farewell};
use crate::ports::engine::{EngineRequest, RequestId};
use crate::state::{State, WindowKind};
use solstice_domain::ids::{TabId, WindowId};
use solstice_domain::time::{SECOND, Timestamp};
use std::collections::{BTreeMap, BTreeSet};

/// Chromium itself gives up on a page that says nothing after a second or two. This is for what
/// would keep it from doing so: nobody waits forever for a browser to end.
const PATIENCE: i64 = 5 * SECOND;

/// What ends once every page agreed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum End {
    Browser,
    /// The browser goes on without it, as on macOS.
    LastWindow,
}

#[derive(Debug)]
pub(crate) struct Leaving {
    end: End,
    /// Those that close first: the last one if the user closed it, and the one opened to ask. The
    /// others come back at the next launch.
    windows: Vec<WindowId>,
    /// The pages that were asked and are still there. Asking twice would close them by force.
    asked: BTreeSet<TabId>,
    /// Those the user gives up, whose question waits for the others.
    given_up: BTreeMap<TabId, RequestId>,
    /// The last time a page or the user was asked something.
    since: Timestamp,
    /// The end was announced: nothing begins any more.
    is_over: bool,
}

/// Ends the browser or its last window as soon as the pages agree. Asked a second time, it only
/// shows the question that waits for an answer.
pub(super) fn leave(ctx: &mut Context<'_>, end: End, closing: Option<WindowId>) {
    let leaving = ctx.state.leaving.get_or_insert_with(|| Leaving {
        end,
        windows: closing.into_iter().collect(),
        asked: BTreeSet::new(),
        given_up: BTreeMap::new(),
        since: ctx.now,
        is_over: false,
    });
    if leaving.is_over {
        ctx.effect(Effect::Quit);
        return;
    }
    if end == End::Browser {
        // More than the last window, which may have been closing.
        leaving.end = end;
    }
    show_next(ctx);
    proceed(ctx);
}

/// Goes on once the pages asked last are gone, or given up by the user.
pub(super) fn proceed(ctx: &mut Context<'_>) {
    let is_asking = is_asking(ctx.state);
    let pages = &ctx.state.pages;
    let Some(leaving) = ctx.state.leaving.as_mut().filter(|it| !it.is_over) else {
        return;
    };
    leaving.asked.retain(|tab| pages.contains_key(tab));
    let is_silent = |tab: &TabId| !leaving.given_up.contains_key(tab);
    let is_late = ctx.now.since(leaving.since) >= PATIENCE;
    if is_asking || (leaving.asked.iter().any(is_silent) && !is_late) {
        return;
    }
    let next = next_pages(ctx);
    if next.is_empty() {
        finish(ctx);
    } else {
        ask(ctx, next);
    }
}

/// The page the user looks at, then those of the tabs, then those that would leave no trace.
fn next_pages(ctx: &Context<'_>) -> Vec<TabId> {
    let front = ctx.window().and_then(|window| {
        let preview = window.preview.map(|preview| preview.tab);
        preview.or_else(|| ctx.state.active_tab(window))
    });
    let mut turns: BTreeMap<u8, Vec<TabId>> = BTreeMap::new();
    for (tab, live) in &ctx.state.pages {
        let is_asked = |leaving: &Leaving| leaving.asked.contains(tab);
        let has_nothing = !tabs::may_object(live) || tabs::is_tools(&live.page.url);
        if ctx.state.leaving.as_ref().is_some_and(is_asked) || has_nothing {
            continue;
        }
        let turn = match ctx.state.workspace_with(*tab) {
            _ if front == Some(*tab) => 0,
            Some(_) => 1,
            None => 2,
        };
        turns.entry(turn).or_default().push(*tab);
    }
    turns.into_values().next().unwrap_or_default()
}

fn ask(ctx: &mut Context<'_>, pages: Vec<TabId>) {
    if let Some(leaving) = &mut ctx.state.leaving {
        leaving.asked.extend(&pages);
        leaving.since = ctx.now;
    }
    for tab in pages {
        // The page waits for these answers, and could not say anything else until then.
        prompts::withdraw(ctx, tab, |question| {
            matches!(
                question,
                PageQuestion::Dialog { .. }
                    | PageQuestion::LeavePage {
                        departure: Departure::Elsewhere,
                        ..
                    }
            )
        });
        let page = ctx.state.page(tab);
        // One that is closing already was asked, and must answer first.
        if page.is_some_and(|live| live.farewell.is_none()) {
            tabs::ask_to_close(ctx, tab, Farewell::Unload);
        }
    }
}

/// What a page is asked to agree to, when it is because everything ends.
pub(crate) fn departure(state: &State, tab: TabId) -> Option<Departure> {
    let leaving = state.leaving.as_ref()?;
    let is_asked = leaving.asked.contains(&tab);
    is_asked.then_some(match leaving.end {
        End::Browser => Departure::Browser,
        End::LastWindow => Departure::Window,
    })
}

/// A page has something to lose: it comes on screen with its question, unless the user is busy with
/// another one.
pub(crate) fn object(ctx: &mut Context<'_>, tab: TabId) {
    if !is_asking(ctx.state) {
        show(ctx, tab);
    }
}

/// The user gives up what a page would lose. Nothing is lost before the last question.
pub(crate) fn give_up(ctx: &mut Context<'_>, tab: TabId, request: RequestId) {
    match &mut ctx.state.leaving {
        Some(leaving) => {
            leaving.given_up.insert(tab, request);
        }
        None => ctx.engine(EngineRequest::AnswerLeavePage {
            request,
            leave: true,
        }),
    }
    go_on(ctx);
}

/// The user answered a page: here is the question of the next one.
pub(crate) fn go_on(ctx: &mut Context<'_>) {
    if let Some(leaving) = &mut ctx.state.leaving {
        leaving.since = ctx.now;
        show_next(ctx);
    }
}

/// The user would rather keep a page, or needs the browser again: nothing ends, and what was given
/// up is still there. Pages that already left load again when they are shown.
pub(crate) fn stay(ctx: &mut Context<'_>) {
    let Some(leaving) = ctx.state.leaving.take() else {
        return;
    };
    for (tab, request) in leaving.given_up {
        let leave = false;
        ctx.engine(EngineRequest::AnswerLeavePage { request, leave });
        tabs::keep(ctx, tab);
    }
    for tab in leaving.asked {
        prompts::withdraw(ctx, tab, is_about_the_end);
    }
}

/// Whether pages may load. What leaves its place to the end of the browser must not come back.
pub(super) fn lets_pages_load(state: &State) -> bool {
    let leaving = state.leaving.as_ref();
    leaving.is_none_or(|leaving| !leaving.is_over && is_asking(state))
}

fn finish(ctx: &mut Context<'_>) {
    let Some(leaving) = &mut ctx.state.leaving else {
        return;
    };
    let windows = std::mem::take(&mut leaving.windows);
    let given_up = std::mem::take(&mut leaving.given_up);
    let end = leaving.end;
    leaving.is_over = true;
    for window in windows {
        remove(ctx.state, window);
    }
    match end {
        // The engine lets go of the pages that were given up.
        End::Browser => ctx.effect(Effect::Quit),
        End::LastWindow => {
            ctx.state.leaving = None;
            if ctx.state.windows.is_empty() {
                // Nothing may play or work behind the back of the user.
                ctx.state.pages.clear();
                return;
            }
            // The user opened another window in the meantime.
            for request in given_up.into_values() {
                let leave = true;
                ctx.engine(EngineRequest::AnswerLeavePage { request, leave });
            }
        }
    }
}

/// Shows the question that has waited longest.
fn show_next(ctx: &mut Context<'_>) {
    let mut prompts = ctx.state.prompts.iter();
    let next = prompts.find(|prompt| holds_the_end(&prompt.question));
    if let Some(tab) = next.map(|prompt| prompt.tab) {
        show(ctx, tab);
    }
}

fn show(ctx: &mut Context<'_>, tab: TabId) {
    let before: Vec<_> = ctx.state.windows.keys().copied().collect();
    // The tabs of private windows leave with the last of them: only the others can be without one.
    if !stand_by(ctx, tab) {
        open(ctx, WindowKind::Main);
    }
    if ctx.state.shown_in(tab).is_none() {
        tabs::activate_tab(ctx, tab);
    }
    let window = ctx.window;
    if let Some(leaving) = &mut ctx.state.leaving
        && !before.contains(&window)
    {
        leaving.windows.push(window);
    }
    raise(ctx);
    if let Some(window) = ctx.window_mut() {
        // It would hide the question.
        window.overlay = None;
    }
}

fn is_asking(state: &State) -> bool {
    let mut prompts = state.prompts.iter();
    prompts.any(|prompt| holds_the_end(&prompt.question))
}

/// Questions whose answer decides whether the browser may end.
const fn holds_the_end(question: &PageQuestion) -> bool {
    matches!(
        question,
        PageQuestion::LeavePage {
            departure: Departure::Tab | Departure::Window | Departure::Browser,
            ..
        }
    )
}

const fn is_about_the_end(question: &PageQuestion) -> bool {
    matches!(
        question,
        PageQuestion::LeavePage {
            departure: Departure::Window | Departure::Browser,
            ..
        }
    )
}
