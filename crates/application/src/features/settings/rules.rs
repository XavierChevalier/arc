//! The form that adds and changes rules for links. The rules themselves belong to `routing`.

use super::{RuleDraft, RuleForm};
use crate::core::Context;
use crate::features::routing::{self, RoutingCommand};
use solstice_domain::ids::RuleId;
use solstice_domain::routing::{MatchKind, RouteTarget, RoutingRule, validate_pattern};

/// An unknown id is that of a rule that was just removed.
pub(super) fn edit(ctx: &mut Context<'_>, id: Option<RuleId>) {
    let draft = match id {
        None => Some(RuleDraft {
            kind: MatchKind::Host,
            pattern: String::new(),
            target: ctx.window().map_or(RouteTarget::ActiveSpace, |window| {
                RouteTarget::Space(window.space)
            }),
        }),
        Some(id) => rule(ctx, id).map(|rule| RuleDraft {
            kind: rule.kind,
            pattern: rule.pattern,
            target: rule.target,
        }),
    };
    ctx.state.settings_form.rule = draft.map(|draft| RuleForm {
        replacing: id,
        draft,
        problem: None,
    });
}

fn rule(ctx: &Context<'_>, id: RuleId) -> Option<RoutingRule> {
    ctx.state.rules.iter().find(|rule| rule.id == id).cloned()
}

/// Once a mistake was shown, it leaves as soon as it is corrected.
pub(super) fn draft(ctx: &mut Context<'_>, draft: RuleDraft) {
    if let Some(form) = &mut ctx.state.settings_form.rule {
        form.draft = draft;
        if form.problem.is_some() {
            form.problem = validate_pattern(form.draft.kind, &form.draft.pattern).err();
        }
    }
}

pub(super) fn save(ctx: &mut Context<'_>) {
    let Some(mut form) = ctx.state.settings_form.rule.take() else {
        return;
    };
    if let Err(problem) = validate_pattern(form.draft.kind, &form.draft.pattern) {
        form.problem = Some(problem);
        ctx.state.settings_form.rule = Some(form);
        return;
    }
    let RuleDraft {
        kind,
        pattern,
        target,
    } = form.draft;
    // If the rule was removed in the meantime, what was typed is not lost: it becomes a new one.
    let command = match form.replacing.and_then(|id| rule(ctx, id)) {
        Some(known) => RoutingCommand::Update(RoutingRule {
            kind,
            pattern,
            target,
            ..known
        }),
        None => RoutingCommand::Add {
            kind,
            pattern,
            target,
        },
    };
    routing::handle(ctx, command);
}
