//! The editor: which tweak it is about, and what it changes.

use super::{TweakEditor, TweakPanel, picking};
use crate::core::Context;
use crate::effect::Effect;
use crate::features::tabs;
use crate::ports::storage::DocumentKey;
use crate::state::State;
use solstice_domain::ids::{TabId, TweakId};
use solstice_domain::page::Disposition;
use solstice_domain::tweaks::{
    MAX_FONT_SCALE, MIN_FONT_SCALE, Tweak, normalize_host, safe_selector,
};
use solstice_domain::web_address::host_of;

/// The site a tab shows, as tweaks name it. `None` for pages of the browser and files.
pub(super) fn site_of(state: &State, tab: TabId) -> Option<String> {
    if state.internal_page(tab).is_some() {
        return None;
    }
    normalize_host(&host_of(state.address(tab)?)?)
}

pub(super) fn written_for<'a>(state: &'a State, host: &str) -> Vec<&'a Tweak> {
    let mut tweaks: Vec<_> = state.tweaks.iter().filter(|t| t.covers(host)).collect();
    tweaks.sort_by_key(|tweak| (tweak.host.split('.').count(), tweak.id));
    tweaks
}

pub(super) fn edit(ctx: &mut Context<'_>, tab: TabId) {
    let Some(host) = site_of(ctx.state, tab) else {
        return;
    };
    // The last one has the last word on the page: it is the one whose changes show.
    let known = written_for(ctx.state, &host).last().map(|tweak| tweak.id);
    let tweak = known.unwrap_or_else(|| create(ctx, &host));
    open(ctx, tweak, tab);
}

pub(super) fn add(ctx: &mut Context<'_>, tab: TabId) {
    if let Some(host) = site_of(ctx.state, tab) {
        let tweak = create(ctx, &host);
        open(ctx, tweak, tab);
    }
}

fn create(ctx: &mut Context<'_>, host: &str) -> TweakId {
    let id: TweakId = ctx.state.ids.allocate();
    let mut tweak = Tweak::new(id, host);
    let taken = |name: &str| ctx.state.tweaks.iter().any(|other| other.name == name);
    let mut number = 2;
    while taken(&tweak.name) {
        tweak.name = format!("{host} {number}");
        number += 1;
    }
    ctx.state.tweaks.push(tweak);
    id
}

pub(super) fn edit_tweak(ctx: &mut Context<'_>, id: TweakId) {
    let Some(host) = ctx.state.tweak(id).map(|tweak| tweak.host.clone()) else {
        return;
    };
    let current = ctx
        .window()
        .and_then(|window| ctx.state.active_tab(window))
        .filter(|tab| {
            let site = site_of(ctx.state, *tab);
            let tweak = ctx.state.tweak(id);
            site.is_some_and(|site| tweak.is_some_and(|tweak| tweak.covers(&site)))
        });
    let tab = current.or_else(|| tabs::open(ctx, &format!("https://{host}/"), Disposition::NewTab));
    if let Some(tab) = tab {
        open(ctx, id, tab);
    }
}

fn open(ctx: &mut Context<'_>, tweak: TweakId, tab: TabId) {
    let previous = ctx.window().and_then(|window| window.tweak_editor.clone());
    if let Some(previous) = &previous {
        if (previous.tweak, previous.tab) == (tweak, tab) {
            return;
        }
        close(ctx);
    }
    if let Some(window) = ctx.window_mut() {
        window.tweak_editor = Some(TweakEditor {
            tweak,
            tab,
            panel: previous.map(|editor| editor.panel).unwrap_or_default(),
            picking: false,
            script: None,
        });
    }
}

pub(super) fn close(ctx: &mut Context<'_>) {
    picking::stop(ctx);
    run_script(ctx);
    let editor = ctx
        .window_mut()
        .and_then(|window| window.tweak_editor.take());
    if let Some(editor) = editor {
        forget_if_useless(ctx, editor.tweak);
    }
}

/// Opening the editor creates a tweak. Without any setting it would only clutter the library.
fn forget_if_useless(ctx: &mut Context<'_>, id: TweakId) {
    if ctx.state.tweak(id).is_some_and(changes_nothing) {
        ctx.state.tweaks.retain(|tweak| tweak.id != id);
    }
}

/// The tweaks, without the one just created by opening the editor: looking at a page, above all in
/// a private window, writes its address nowhere.
pub(crate) fn worth_saving(state: &State) -> Vec<Tweak> {
    let written = |tweak: &&Tweak| !changes_nothing(tweak);
    state.tweaks.iter().filter(written).cloned().collect()
}

fn changes_nothing(tweak: &Tweak) -> bool {
    *tweak
        == Tweak {
            name: tweak.name.clone(),
            enabled: tweak.enabled,
            ..Tweak::new(tweak.id, tweak.host.clone())
        }
}

pub(super) fn show_panel(ctx: &mut Context<'_>, panel: TweakPanel) {
    if panel != TweakPanel::Hidden {
        picking::stop(ctx);
    }
    if let Some(editor) = editor(ctx) {
        editor.panel = panel;
    }
}

pub(super) fn editor<'c>(ctx: &'c mut Context<'_>) -> Option<&'c mut TweakEditor> {
    ctx.window_mut()?.tweak_editor.as_mut()
}

/// Changes a tweak, if that makes a difference: any other access would inject everything again.
pub(super) fn change(ctx: &mut Context<'_>, id: TweakId, change: impl FnOnce(&mut Tweak)) {
    let Some(index) = ctx.state.tweaks.iter().position(|tweak| tweak.id == id) else {
        return;
    };
    let mut tweak = ctx.state.tweaks[index].clone();
    change(&mut tweak);
    if tweak != ctx.state.tweaks[index] {
        ctx.state.tweaks[index] = tweak;
    }
}

pub(super) fn update(ctx: &mut Context<'_>, new: Tweak) {
    change(ctx, new.id, |tweak| {
        let host = std::mem::take(&mut tweak.host);
        *tweak = sound(Tweak { host, ..new });
    });
}

/// Within the bounds of the interface, whatever was sent.
fn sound(tweak: Tweak) -> Tweak {
    let within = |value: f32, least: f32, most: f32, neutral: f32| {
        if value.is_finite() {
            value.clamp(least, most)
        } else {
            neutral
        }
    };
    let slider = |value| within(value, -1.0, 1.0, 0.0);
    Tweak {
        saturation: slider(tweak.saturation),
        brightness: slider(tweak.brightness),
        contrast: slider(tweak.contrast),
        font_scale: within(tweak.font_scale, MIN_FONT_SCALE, MAX_FONT_SCALE, 1.0),
        hidden: tweak
            .hidden
            .into_iter()
            .filter(|selector| safe_selector(selector).is_some())
            .collect(),
        ..tweak
    }
}

pub(super) fn write_script(ctx: &mut Context<'_>, script: String) {
    if let Some(editor) = editor(ctx) {
        editor.script = Some(script);
    }
}

pub(super) fn run_script(ctx: &mut Context<'_>) {
    let written = editor(ctx).and_then(|editor| Some((editor.tweak, editor.script.take()?)));
    if let Some((id, script)) = written {
        change(ctx, id, |tweak| tweak.script = script);
    }
}

pub(super) fn reset(ctx: &mut Context<'_>, id: TweakId) {
    for window in ctx.state.windows.values_mut() {
        if let Some(editor) = window.tweak_editor.as_mut().filter(|e| e.tweak == id) {
            editor.script = None;
        }
    }
    change(ctx, id, |tweak| {
        *tweak = Tweak {
            name: std::mem::take(&mut tweak.name),
            enabled: tweak.enabled,
            ..Tweak::new(tweak.id, std::mem::take(&mut tweak.host))
        };
    });
}

pub(super) fn delete(ctx: &mut Context<'_>, id: TweakId) {
    let current = ctx.window;
    let editing: Vec<_> = ctx
        .state
        .windows
        .values()
        .filter(|window| window.tweak_editor.as_ref().is_some_and(|e| e.tweak == id))
        .map(|window| window.id)
        .collect();
    for window in editing {
        ctx.window = window;
        picking::stop(ctx);
        if let Some(window) = ctx.window_mut() {
            window.tweak_editor = None;
        }
    }
    ctx.window = current;
    ctx.state.tweaks.retain(|tweak| tweak.id != id);
    ctx.effect(Effect::ForgetPrevious(DocumentKey::Tweaks));
}

pub(super) fn tab_closed(ctx: &mut Context<'_>, tab: TabId) {
    let current = ctx.window;
    let concerned = ctx.state.windows.values().find(|window| {
        let editor = window.tweak_editor.as_ref();
        editor.is_some_and(|editor| editor.tab == tab)
    });
    if let Some(window) = concerned.map(|window| window.id) {
        ctx.window = window;
        close(ctx);
        ctx.window = current;
    }
}
