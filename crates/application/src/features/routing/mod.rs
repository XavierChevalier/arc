//! "Links that match X open in Y", and links given by other applications.

use crate::core::Context;
use crate::features::tabs;
use solstice_domain::ids::RuleId;
use solstice_domain::page::Disposition;
use solstice_domain::routing::{MatchKind, RouteTarget, RoutingRule};

#[derive(Clone, Debug, PartialEq)]
pub enum RoutingCommand {
    /// Refused when the pattern is not usable.
    Add {
        kind: MatchKind,
        pattern: String,
        target: RouteTarget,
    },
    Update(RoutingRule),
    Move {
        rule: RuleId,
        index: usize,
    },
    Remove(RuleId),
}

pub(crate) fn handle(ctx: &mut Context<'_>, command: RoutingCommand) {
    let _ = (ctx, command);
}

/// Opens addresses that come from outside: another application, or the command line.
pub(crate) fn receive(ctx: &mut Context<'_>, addresses: Vec<String>) {
    for address in addresses {
        tabs::open(ctx, &address, Disposition::NewTab);
    }
}
