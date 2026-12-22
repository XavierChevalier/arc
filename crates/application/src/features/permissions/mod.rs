//! What sites are allowed to do, and the panel about the site on screen.

use crate::core::Context;
use solstice_domain::permissions::{PermissionDecision, PermissionKind};

/// About the site of the active tab, in the profile of its space.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SiteCommand {
    /// Shows or hides the panel.
    TogglePanel,
    SetPermission {
        origin: String,
        permission: PermissionKind,
        /// `None` asks again next time.
        decision: Option<PermissionDecision>,
    },
    ResetPermissions(String),
    /// Trackers are blocked, or not, on this host.
    SetProtection {
        host: String,
        on: bool,
    },
    /// Forgets cookies and stored data of the site.
    ClearData(String),
}

pub(crate) fn handle(ctx: &mut Context<'_>, command: SiteCommand) {
    let _ = (ctx, command);
}

pub(crate) fn tick(ctx: &mut Context<'_>) {
    let _ = ctx;
}
