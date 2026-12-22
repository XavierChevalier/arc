//! "Links that match X open in Y", and links given by other applications.

use crate::core::Context;
use crate::features::tabs::{self, TabCommand};
use crate::features::toasts::{self, Message, Offer, Problem};
use crate::features::{preview, windows};
use crate::state::WindowKind;
use solstice_domain::ids::{RuleId, SpaceId};
use solstice_domain::page::Disposition;
use solstice_domain::routing::{
    MatchKind, RouteTarget, RoutingRule, RoutingTable, validate_pattern,
};
use solstice_domain::settings::ExternalLinkTarget;

#[derive(Clone, Debug, PartialEq)]
pub enum RoutingCommand {
    /// Refused when the pattern is not usable.
    Add {
        kind: MatchKind,
        pattern: String,
        target: RouteTarget,
    },
    /// Refused as well when the pattern is not usable.
    Update(RoutingRule),
    /// `index` is counted before the move; past the end means last.
    Move {
        rule: RuleId,
        index: usize,
    },
    Remove(RuleId),
}

pub(crate) fn handle(ctx: &mut Context<'_>, command: RoutingCommand) {
    match command {
        RoutingCommand::Add {
            kind,
            pattern,
            target,
        } => {
            let pattern = pattern.trim().to_owned();
            if validate_pattern(kind, &pattern).is_ok() {
                let id = ctx.state.ids.allocate();
                ctx.state.rules.push(RoutingRule {
                    id,
                    kind,
                    pattern,
                    target,
                    enabled: true,
                });
            }
        }
        RoutingCommand::Update(rule) => {
            if let Some(index) = position(ctx, rule.id)
                && validate_pattern(rule.kind, &rule.pattern).is_ok()
                && ctx.state.rules[index] != rule
            {
                ctx.state.rules[index] = rule;
            }
        }
        RoutingCommand::Move { rule, index } => {
            if let Some(from) = position(ctx, rule) {
                let to = if from < index { index - 1 } else { index };
                let rules = &mut *ctx.state.rules;
                let rule = rules.remove(from);
                rules.insert(to.min(rules.len()), rule);
            }
        }
        RoutingCommand::Remove(rule) => {
            if let Some(index) = position(ctx, rule) {
                ctx.state.rules.remove(index);
            }
        }
    }
}

fn position(ctx: &Context<'_>, rule: RuleId) -> Option<usize> {
    ctx.state.rules.iter().position(|other| other.id == rule)
}

/// Opens addresses that come from outside: another application, or the command line. None at all
/// means that the user launched the browser again: a window comes to the front.
pub(crate) fn receive(ctx: &mut Context<'_>, addresses: Vec<String>) {
    if addresses.is_empty() {
        windows::enter(ctx);
        windows::raise(ctx);
        return;
    }
    let table = RoutingTable::new(&ctx.state.rules);
    for address in addresses {
        let address = address.trim();
        if is_acceptable(address) {
            let target = table.route(address);
            open(ctx, address, target);
        } else {
            ctx.say(Message::Problem(Problem::AddressRefused));
        }
    }
}

/// Nothing outside may open the pages of the browser, nor make it launch other applications.
fn is_acceptable(address: &str) -> bool {
    address.split_once(':').is_some_and(|(scheme, _)| {
        ["http", "https", "file"]
            .iter()
            .any(|known| scheme.eq_ignore_ascii_case(known))
    })
}

fn open(ctx: &mut Context<'_>, address: &str, target: Option<RouteTarget>) {
    let target = match target {
        // The space of a rule may be gone.
        Some(RouteTarget::Space(space)) => ctx
            .state
            .workspace
            .space(space)
            .map(|space| RouteTarget::Space(space.id)),
        target => target,
    };
    let usual = match ctx.state.settings.external_links {
        ExternalLinkTarget::MiniWindow => RouteTarget::MiniWindow,
        ExternalLinkTarget::ActiveSpace => RouteTarget::ActiveSpace,
    };
    match target.unwrap_or(usual) {
        RouteTarget::MiniWindow => {
            if tabs::admit(ctx, address, None, None) {
                preview::open_mini(ctx, address, None);
            }
        }
        RouteTarget::ActiveSpace => {
            come_to_main_window(ctx);
            tabs::open(ctx, address, Disposition::NewTab);
        }
        RouteTarget::Space(space) => open_in(ctx, address, space),
    }
}

/// Links from outside are never private, and the user is in another application.
fn come_to_main_window(ctx: &mut Context<'_>) {
    windows::enter_kind(ctx, WindowKind::Main);
    windows::raise(ctx);
}

/// In its own space, without taking the user away from theirs.
fn open_in(ctx: &mut Context<'_>, address: &str, space: SpaceId) {
    come_to_main_window(ctx);
    if ctx.window().is_some_and(|window| window.space == space) {
        tabs::open(ctx, address, Disposition::NewTab);
        return;
    }
    if !tabs::admit(ctx, address, None, None) {
        return;
    }
    let name = ctx
        .state
        .workspace
        .space(space)
        .map(|space| space.name.clone());
    if let (Some(tab), Some(space)) = (tabs::insert(ctx, address, space, 0), name) {
        let message = Message::LinkOpenedIn { space };
        let show = TabCommand::Activate(tab.into());
        toasts::show(ctx, message, Some((Offer::Show, show.into())));
    }
}
