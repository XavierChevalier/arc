//! How large pages are shown. The user changes it from a page, and it is that of the whole site.

use crate::core::Context;
use crate::state::State;
use solstice_domain::ids::TabId;
use solstice_domain::page::{DEFAULT_ZOOM, Zooms, zoom_in, zoom_out, zoom_percent};

pub(super) fn enlarge(ctx: &mut Context<'_>, tab: TabId) {
    show_at(ctx, tab, zoom_in(ctx.state.zoom(tab)));
}

pub(super) fn reduce(ctx: &mut Context<'_>, tab: TabId) {
    show_at(ctx, tab, zoom_out(ctx.state.zoom(tab)));
}

pub(super) fn reset(ctx: &mut Context<'_>, tab: TabId) {
    show_at(ctx, tab, DEFAULT_ZOOM);
}

pub(super) fn show_at(ctx: &mut Context<'_>, tab: TabId, factor: f64) {
    let state = &mut *ctx.state;
    // Several pages of the site may tell the same change.
    if zoom_percent(state.zoom(tab)) == zoom_percent(factor) {
        return;
    }
    if let Some(live) = state.pages.get(&tab) {
        let profile = live.storage.profile();
        state.zooms.set(profile, &live.page.url, factor);
    }
}

/// The zooms, without those of private windows, whose profile is never saved.
pub(crate) fn worth_saving(state: &State) -> Zooms {
    let mut zooms = (*state.zooms).clone();
    zooms.retain_profiles(|profile| state.workspace.profile(profile).is_some());
    zooms
}
