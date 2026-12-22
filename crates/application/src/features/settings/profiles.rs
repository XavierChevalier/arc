//! The field that names profiles. The profiles themselves belong to `spaces`.

use super::ProfileForm;
use crate::core::Context;
use crate::features::spaces::{self, ProfileCommand};
use solstice_domain::ids::ProfileId;

/// An unknown id is that of a profile that was just deleted.
pub(super) fn edit(ctx: &mut Context<'_>, id: Option<ProfileId>) {
    let name = match id {
        None => Some(String::new()),
        Some(id) => ctx.state.workspace.profile(id).map(|it| it.name.clone()),
    };
    ctx.state.settings_form.profile = name.map(|name| ProfileForm {
        replacing: id,
        name,
    });
}

pub(super) fn draft(ctx: &mut Context<'_>, name: String) {
    if let Some(form) = &mut ctx.state.settings_form.profile {
        form.name = name;
    }
}

/// Goes on waiting for a name that says something.
pub(super) fn save(ctx: &mut Context<'_>) {
    let form = &mut ctx.state.settings_form.profile;
    let Some(ProfileForm { replacing, name }) = form.take_if(|form| !form.name.trim().is_empty())
    else {
        return;
    };
    let command = match replacing {
        Some(profile) => ProfileCommand::Rename { profile, name },
        None => ProfileCommand::Create { name },
    };
    spaces::handle_profile(ctx, command);
}
