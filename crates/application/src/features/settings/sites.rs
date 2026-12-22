//! The sites where trackers are let through.

use super::{SiteForm, change};
use crate::core::Context;
use solstice_domain::web_address::host_of;

pub(super) fn draft(ctx: &mut Context<'_>, text: String) {
    ctx.state.settings_form.exception = SiteForm {
        text,
        refused: false,
    };
}

pub(super) fn add(ctx: &mut Context<'_>) {
    let form = &mut ctx.state.settings_form.exception;
    let Some(site) = site(&form.text) else {
        form.refused = !form.text.trim().is_empty();
        return;
    };
    *form = SiteForm::default();
    change(ctx, |settings| settings.tracker_exceptions.push(site));
}

/// The host in what the user typed: a name, or a whole address.
pub(super) fn site(text: &str) -> Option<String> {
    let text = text.trim();
    let address = if text.contains("://") {
        text.to_owned()
    } else {
        format!("https://{text}")
    };
    host_of(&address)
}
