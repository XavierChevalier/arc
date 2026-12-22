//! How the connection to a site looks, wherever it is told.

use crate::view::View;
use solstice_domain::ids::TabId;
use solstice_domain::page::ConnectionSecurity;
use solstice_domain::web_address::connection_security;
use solstice_ui::prelude::Color;

/// The connection of the page of a tab.
pub(crate) fn security_of(view: &View<'_>, tab: TabId) -> Option<ConnectionSecurity> {
    let promised = connection_security(view.state.address(tab)?, false);
    let Some(page) = view.state.page(tab).map(|page| &page.page) else {
        return Some(promised);
    };
    // Until the site answers, nothing is known: warning about every page that opens would teach
    // people to look away.
    let is_early = page.loading && page.security == ConnectionSecurity::Insecure;
    let is_ours = promised == ConnectionSecurity::Internal;
    Some(if is_early || is_ours {
        promised
    } else {
        page.security
    })
}

/// A safe connection is the usual one: it does not ask for attention.
pub(crate) fn emblem(view: &View<'_>, security: ConnectionSecurity) -> (&'static str, Color) {
    let colors = view.tokens().colors;
    match security {
        ConnectionSecurity::Secure => ("lock", colors.text_muted),
        ConnectionSecurity::Insecure => ("lock-open", colors.warning),
        ConnectionSecurity::Broken => ("warning", colors.danger),
        ConnectionSecurity::Local => ("screen", colors.text_muted),
        ConnectionSecurity::Internal => ("sun", colors.text_muted),
    }
}
