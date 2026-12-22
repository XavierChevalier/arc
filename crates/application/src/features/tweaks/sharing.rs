//! Tweaks given to someone, or received, as text.

use super::TweakImport;
use crate::asks::Purpose;
use crate::core::Context;
use crate::effect::SystemRequest;
use crate::features::toasts::{Message, Problem};
use crate::reply::Reply;
use solstice_domain::ids::TweakId;
use solstice_domain::tweaks::{ImportedTweak, export_tweaks, import_tweaks};

pub(super) fn export(ctx: &mut Context<'_>, id: TweakId) {
    if let Some(text) = ctx.state.tweak(id).map(|tweak| export_tweaks([tweak])) {
        ctx.copy(text);
        ctx.say(Message::TweakCopied);
    }
}

pub(super) fn import(ctx: &mut Context<'_>) {
    let ask = ctx.ask(Purpose::TweaksFromClipboard);
    ctx.system(SystemRequest::Paste { ask });
}

pub(super) fn receive(ctx: &mut Context<'_>, reply: Reply) {
    let Reply::Pasted(text) = reply else {
        return;
    };
    let Some(text) = text.filter(|text| !text.trim().is_empty()) else {
        ctx.say(Message::Problem(Problem::ClipboardEmpty));
        return;
    };
    match import_tweaks(&text, &mut ctx.state.ids) {
        Ok(tweaks) => {
            let window = ctx.window;
            ctx.state.tweak_import = Some(TweakImport { window, tweaks });
        }
        Err(_) => ctx.say(Message::Problem(Problem::NotATweak)),
    }
}

pub(super) fn accept(ctx: &mut Context<'_>, with_scripts: bool) {
    let Some(TweakImport { tweaks, .. }) = ctx.state.tweak_import.take() else {
        return;
    };
    let count = tweaks.len();
    let accepted = tweaks.into_iter().map(|received| {
        if with_scripts {
            received.trusting_script()
        } else {
            let ImportedTweak { tweak, .. } = received;
            tweak
        }
    });
    ctx.state.tweaks.extend(accepted);
    ctx.say(Message::TweaksAdded(count));
}
