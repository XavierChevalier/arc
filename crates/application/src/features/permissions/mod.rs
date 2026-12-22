//! What sites are allowed to do, and the panel about the site on screen.

use crate::core::Context;
use crate::effect::{Effect, SystemRequest};
use crate::features::settings::SettingsCommand;
use crate::features::toasts::Message;
use crate::internal_page::SettingsSection;
use crate::ports::engine::{EngineRequest, StorageKind};
use crate::ports::storage::DocumentKey;
use crate::state::{Overlay, State, WindowKind};
use solstice_domain::ids::{ProfileId, TabId};
use solstice_domain::permissions::{
    Grants, PermissionDecision, PermissionGrant, PermissionKind, PermissionOutcome,
    PermissionRequest, decide_together,
};
use solstice_domain::time::DAY;
use solstice_domain::web_address::{host_of, origin_of};
use std::collections::BTreeSet;

/// The lists change every day, and what they block hardly does.
const REFRESH_FILTERS_EVERY: i64 = 3 * DAY;

/// About a site: that of the active tab, in the profile of its space, unless the command names
/// another one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SiteCommand {
    /// Shows or hides the panel.
    TogglePanel,
    /// Leads from the panel to the answers given to every site, in the settings.
    ReviewAnswers,
    SetPermission {
        profile: ProfileId,
        origin: String,
        permission: PermissionKind,
        /// `None` asks again next time.
        decision: Option<PermissionDecision>,
    },
    /// Forgets every answer given to a site.
    ResetPermissions { profile: ProfileId, origin: String },
    /// Trackers are blocked, or not, on this host.
    SetProtection { host: String, on: bool },
    /// Forgets cookies and stored data of the site.
    ClearData(String),
}

/// What a page wants to do.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Asked<'a> {
    pub(crate) tab: TabId,
    pub(crate) origin: &'a str,
    pub(crate) user_gesture: bool,
}

/// Rules on a request before anybody is bothered with it.
pub(crate) fn outcome(
    state: &State,
    asked: Asked<'_>,
    permissions: &[PermissionKind],
) -> PermissionOutcome {
    let Some(profile) = profile_of(state, asked.tab) else {
        return PermissionOutcome::Denied;
    };
    let request = PermissionRequest {
        profile,
        origin: asked.origin,
        user_gesture: asked.user_gesture,
    };
    decide_together(&state.grants, request, permissions)
}

/// Keeps an answer about the site a tab shows. Sites that are nobody's in particular, such as
/// files of this computer, are asked about every time.
pub(crate) fn remember(
    ctx: &mut Context<'_>,
    tab: TabId,
    origin: &str,
    permission: PermissionKind,
    decision: PermissionDecision,
) {
    if let Some(profile) = profile_of(ctx.state, tab) {
        // Refused for the sites and the permissions that cannot be remembered: they stay asked.
        let _ = ctx.state.grants.set(profile, origin, permission, decision);
    }
}

fn profile_of(state: &State, tab: TabId) -> Option<ProfileId> {
    let (StorageKind::Persistent(profile) | StorageKind::Ephemeral(profile)) =
        state.page(tab)?.storage;
    Some(profile)
}

/// The answers, without those given in private windows, whose profile is never saved.
pub(crate) fn worth_saving(state: &State) -> Grants {
    let profiles = state.workspace.profiles();
    let saved: BTreeSet<_> = profiles.iter().map(|profile| profile.id).collect();
    let grants: Vec<PermissionGrant> = (*state.grants).clone().into();
    let kept = grants
        .into_iter()
        .filter(|grant| saved.contains(&grant.profile));
    kept.collect::<Vec<_>>().into()
}

pub(crate) fn handle(ctx: &mut Context<'_>, command: SiteCommand) {
    match command {
        SiteCommand::TogglePanel => toggle_panel(ctx),
        SiteCommand::ReviewAnswers => review_answers(ctx),
        SiteCommand::SetPermission {
            profile,
            origin,
            permission,
            decision,
        } => {
            if let Some(decision) = decision {
                // Only what can be remembered is offered.
                let _ = ctx.state.grants.set(profile, &origin, permission, decision);
            } else {
                ctx.state.grants.reset(profile, &origin, permission);
                ctx.effect(Effect::ForgetPrevious(DocumentKey::Permissions));
            }
        }
        SiteCommand::ResetPermissions { profile, origin } => {
            ctx.state.grants.reset_origin(profile, &origin);
            ctx.effect(Effect::ForgetPrevious(DocumentKey::Permissions));
        }
        SiteCommand::SetProtection { host, on } => set_protection(ctx, &host, on),
        SiteCommand::ClearData(origin) => clear_data(ctx, origin),
    }
}

/// Of the page on screen, or of the space when it shows a page of the browser.
fn current_profile(ctx: &Context<'_>) -> Option<ProfileId> {
    let window = ctx.window()?;
    let shown = ctx.state.active_tab(window);
    shown
        .and_then(|tab| profile_of(ctx.state, tab))
        .or_else(|| ctx.state.active_profile(window))
}

fn active_page(ctx: &Context<'_>) -> Option<TabId> {
    let tab = ctx.state.active_tab(ctx.window()?)?;
    ctx.state.page(tab).map(|_| tab)
}

fn toggle_panel(ctx: &mut Context<'_>) {
    let has_site = active_page(ctx).is_some();
    if let Some(window) = ctx.window_mut() {
        let is_open = matches!(window.overlay, Some(Overlay::SitePanel));
        window.overlay = (has_site && !is_open).then_some(Overlay::SitePanel);
    }
}

fn review_answers(ctx: &mut Context<'_>) {
    if let Some(window) = ctx.window_mut() {
        window
            .overlay
            .take_if(|overlay| *overlay == Overlay::SitePanel);
    }
    ctx.run(SettingsCommand::Open(SettingsSection::Privacy));
}

fn set_protection(ctx: &mut Context<'_>, host: &str, on: bool) {
    let host = host.trim_matches('.').to_lowercase();
    let mut exceptions = ctx.state.tracker_exceptions();
    let is_lifted = exceptions.any(|exception| is_within(&host, exception));
    drop(exceptions);
    if host.is_empty() || is_lifted != on {
        return;
    }
    // An exception for a whole site also covers its sub-domains.
    let covers = |exception: &String| is_within(&host, exception);
    let is_private = ctx
        .window()
        .is_some_and(|it| it.kind == WindowKind::Private);
    if on {
        ctx.state.private_exceptions.retain(|it| !covers(it));
        if ctx.state.settings.tracker_exceptions.iter().any(covers) {
            let saved = &mut ctx.state.settings.tracker_exceptions;
            saved.retain(|it| !covers(it));
            ctx.effect(Effect::ForgetPrevious(DocumentKey::Settings));
        }
    } else if is_private {
        ctx.state.private_exceptions.push(host.clone());
    } else {
        ctx.state.settings.tracker_exceptions.push(host.clone());
    }
    // The page was loaded under the other rule.
    reload_if(ctx, |address| {
        host_of(address).is_some_and(|shown| is_within(&shown, &host))
    });
}

fn is_within(host: &str, parent: &str) -> bool {
    host.strip_suffix(parent)
        .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
}

fn clear_data(ctx: &mut Context<'_>, origin: String) {
    let Some(profile) = current_profile(ctx) else {
        return;
    };
    ctx.engine(EngineRequest::ClearData {
        profile,
        origin: Some(origin.clone()),
        cookies: true,
        // The cache is shared by every site, and holds nothing about the user.
        cache: false,
    });
    reload_if(ctx, |address| origin_of(address).as_ref() == Some(&origin));
    ctx.say(Message::DataCleared);
}

/// Loads the page on screen again, if it is about the site concerned.
fn reload_if(ctx: &mut Context<'_>, concerned: impl Fn(&str) -> bool) {
    let Some(tab) = active_page(ctx) else {
        return;
    };
    if ctx.state.address(tab).is_some_and(concerned) {
        let ignore_cache = true;
        ctx.engine(EngineRequest::Reload { tab, ignore_cache });
    }
}

pub(crate) fn tick(ctx: &mut Context<'_>) {
    let asked_lately = ctx
        .state
        .filters_asked_at
        .is_some_and(|asked| ctx.now.since(asked) < REFRESH_FILTERS_EVERY);
    if ctx.state.settings.block_trackers && !asked_lately {
        ctx.state.filters_asked_at = Some(ctx.now);
        ctx.system(SystemRequest::RefreshFilters);
    }
}
