//! The form of a rule for links, new or not.

use super::parts::{Field, Words, form};
use super::rules::place;
use crate::Element;
use crate::library::parts::detail;
use crate::view::View;
use solstice_application::Command;
use solstice_application::features::settings::{RuleDraft, RuleForm, SettingsCommand};
use solstice_domain::routing::{MatchKind, RouteTarget};
use solstice_ui::controls::{ButtonLook, button, select};
use solstice_ui::prelude::*;

const KINDS: [MatchKind; 4] = [
    MatchKind::Host,
    MatchKind::Contains,
    MatchKind::Prefix,
    MatchKind::Regex,
];

const fn example(kind: MatchKind) -> &'static str {
    match kind {
        MatchKind::Host => "example.com",
        MatchKind::Contains => "/meetings/",
        MatchKind::Prefix => "https://example.com/docs",
        MatchKind::Regex => r"^https://.+\.example\.com/",
    }
}

fn changed(draft: &RuleDraft, change: impl FnOnce(&mut RuleDraft)) -> Command {
    let mut draft = draft.clone();
    change(&mut draft);
    SettingsCommand::DraftRule(draft).into()
}

pub(super) fn view(view: &View<'_>, open: &RuleForm) -> Element {
    let tokens = &view.look.on_panel();
    let words = view.words;
    let draft = &open.draft;
    let typed = draft.clone();
    let input = text_field(draft.pattern.clone())
        .placeholder(example(draft.kind))
        .on_change(move |text| changed(&typed, |draft| draft.pattern = text))
        .on_submit(|_| SettingsCommand::SaveRule.into())
        .on_cancel(SettingsCommand::CancelRule.into());
    let pattern = Field {
        label: words.settings_rule_pattern(),
        hint: Some(words.rule_advice(draft.kind)),
        problem: open.problem.as_ref().map(|it| words.rule_problem(it)),
        input,
    };
    let condition = row()
        .wrap()
        .gap(14.0)
        .align(Align::Start)
        .child(kind(view, draft).grow(1.0).basis(190.0))
        .child(pattern.first(view).grow(3.0).basis(260.0));
    let save = match open.replacing {
        Some(_) => words.settings_save(),
        None => words.settings_add(),
    };
    let buttons = [
        button(tokens, ButtonLook::Quiet, words.settings_cancel())
            .on_click(SettingsCommand::CancelRule.into()),
        button(tokens, ButtonLook::Primary, save).on_click(SettingsCommand::SaveRule.into()),
    ];
    form([condition, target(view, draft)], buttons)
}

fn named(view: &View<'_>, label: Words, control: Element) -> Element {
    let label = detail(view.tokens(), label).weight(500).decorative();
    column()
        .gap(5.0)
        .min_width(0.0)
        .child(label)
        .child(control.height(32.0))
}

fn kind(view: &View<'_>, draft: &RuleDraft) -> Element {
    let words = view.words;
    let chosen = KINDS.iter().position(|kind| *kind == draft.kind);
    let choices = KINDS.map(|kind| {
        let choose = changed(draft, |draft| draft.kind = kind);
        (words.rule_condition(kind), choose)
    });
    let label = words.settings_rule_when();
    let control = select(&view.look.on_panel(), label.clone(), choices, chosen, "");
    named(view, label, control)
}

fn target(view: &View<'_>, draft: &RuleDraft) -> Element {
    let words = view.words;
    let spaces = view.state.workspace.spaces().iter();
    let targets: Vec<_> = spaces
        .map(|space| RouteTarget::Space(space.id))
        .chain([RouteTarget::ActiveSpace, RouteTarget::MiniWindow])
        .collect();
    let chosen = targets.iter().position(|target| *target == draft.target);
    let choices = targets.into_iter().map(|target| {
        let (_, name) = place(view, target);
        (name, changed(draft, |draft| draft.target = target))
    });
    let label = words.settings_rule_open_in();
    let control = select(
        &view.look.on_panel(),
        label.clone(),
        choices,
        chosen,
        // The space of the rule was deleted.
        words.settings_space_deleted(),
    );
    named(view, label, control.max_width(320.0))
}
