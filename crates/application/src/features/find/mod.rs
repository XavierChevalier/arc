//! Finding words in the active page. The bar is open while the page has a
//! [`FindState`](solstice_domain::page::FindState).

use crate::core::Context;
use crate::ports::engine::EngineEvent;
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FindCommand {
    /// Again while it is open: selects the text.
    Open,
    Close,
    SetQuery(String),
    Next,
    Previous,
}

pub(crate) fn handle(ctx: &mut Context<'_>, command: FindCommand) {
    let _ = (ctx, command);
}

pub(crate) fn on_engine(ctx: &mut Context<'_>, fact: &EngineEvent) {
    let _ = (ctx, fact);
}
