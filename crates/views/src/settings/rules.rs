//! "Links that match X open in Y", in the order they are tried.

use super::order::{Place, carried, steps};
use super::parts::{Group, Words, line};
use super::rule_form;
use crate::Element;
use crate::library::parts::{body, detail};
use crate::sidebar::glyph;
use crate::stage::lettering;
use crate::view::View;
use solstice_application::features::routing::RoutingCommand;
use solstice_application::features::settings::{RuleForm, SettingsCommand};
use solstice_domain::ids::RuleId;
use solstice_domain::routing::{RouteTarget, RoutingRule, validate_pattern};
use solstice_ui::controls::{ButtonLook, MenuItem, button, icon_button, menu, switch, with_icon};
use solstice_ui::prelude::*;

pub(super) fn group(view: &View<'_>) -> Group {
    let texts = view.words;
    let tokens = &view.look.on_panel();
    let form = view.state.settings_form.rule.as_ref();
    let is_new = |form: &&RuleForm| form.replacing.is_none();
    let create = button(tokens, ButtonLook::Plain, texts.settings_new_rule())
        .on_click(SettingsCommand::EditRule(None).into())
        .disabled(form.is_some_and(|form| is_new(&form)));
    let rules = &view.state.rules;
    let rows = rules.iter().enumerate().map(|(rank, rule)| {
        let changed = form.filter(|form| form.replacing == Some(rule.id));
        match changed {
            Some(form) => rule_form::view(view, form).key(("changed", rule.id.0)),
            None => row_of(view, rule, [rank, rules.len()]),
        }
    });
    let nothing = (rules.is_empty() && form.is_none()).then(|| none(view));
    Group::new(texts.settings_rules())
        .hint(texts.settings_rules_hint())
        .tool(with_icon(tokens, create, "plus"))
        .rows(nothing)
        .rows(rows)
        // The last one to be tried, until it is moved.
        .rows(
            form.filter(is_new)
                .map(|form| rule_form::view(view, form).key("new")),
        )
}

fn none(view: &View<'_>) -> Element {
    let tokens = &view.look.on_panel();
    let texts = view.words;
    column()
        .key("none")
        .align(Align::Center)
        .gap(3.0)
        .padding_x(24.0)
        .padding_y(26.0)
        .child(
            icon("arrow-up-right")
                .square(22.0)
                .margin_bottom(5.0)
                .color(tokens.colors.text_muted)
                .decorative(),
        )
        .child(body(tokens, texts.settings_no_rule()).weight(500))
        .child(detail(tokens, texts.settings_no_rule_hint()).text_align(TextAlign::Center))
        .enter(Presence::fade(), motion::PANELS)
}

const PLACE: Place<RuleId> = |rule, index| RoutingCommand::Move { rule, index }.into();

fn row_of(view: &View<'_>, rule: &RoutingRule, [rank, count]: [usize; 2]) -> Element {
    let tokens = &view.look.on_panel();
    let colors = tokens.colors;
    let texts = view.words;
    let toggled = RoutingRule {
        enabled: !rule.enabled,
        ..rule.clone()
    };
    let on = switch(
        tokens,
        texts.settings_rule_active(&rule.pattern),
        rule.enabled,
        RoutingCommand::Update(toggled).into(),
    );
    let edit = icon_button(tokens, "edit", texts.settings_edit(&rule.pattern))
        .on_click(SettingsCommand::EditRule(Some(rule.id)).into());
    let handle = (count > 1).then(|| {
        icon("drag-handle")
            .square(16.0)
            .margin_x(-3.0)
            .color(colors.text_muted)
            .opacity(0.6)
            .decorative()
    });
    let condition = column()
        .grow(1.0)
        .basis(200.0)
        .min_width(0.0)
        .gap(2.0)
        .child(detail(tokens, texts.rule_condition(rule.kind)))
        .child(
            lettering::code(tokens, rule.pattern.clone())
                .color(colors.text)
                .truncate_middle(),
        )
        .children(problem(view, rule));
    let told = row()
        .fill_space()
        .wrap()
        .gap_x(14.0)
        .gap_y(6.0)
        .child(condition)
        .child(target(view, rule.target));
    let told = told
        .when(!rule.enabled, |told| told.opacity(0.5))
        .transition(motion::TOUCH);
    let controls = row()
        .shrink(0.0)
        .gap(2.0)
        .child(on.margin_right(6.0))
        .child(edit)
        .child(more(view, rule, [rank, count]));
    let row = line()
        .key(("rule", rule.id.0))
        .gap_x(12.0)
        .when(count > 1, |row| row.cursor(Cursor::Grab))
        .children(handle)
        .child(told)
        .child(controls)
        .presence(Presence::fade().collapse(), motion::ROWS);
    carried(row, rank, rule.id, PLACE, colors.accent)
}

/// Why the rule sends nothing where it says.
fn problem(view: &View<'_>, rule: &RoutingRule) -> Option<Element> {
    let texts = view.words;
    let unusable = validate_pattern(rule.kind, &rule.pattern).err();
    let why = match (unusable, space_is_gone(view, rule.target)) {
        (Some(problem), _) => texts.rule_problem(&problem),
        (None, true) => texts.settings_rule_space_gone(),
        (None, false) => return None,
    };
    let tokens = view.tokens();
    let color = tokens.colors.warning;
    let sign = icon("warning").square(14.0).shrink(0.0).decorative();
    Some(
        row()
            .key("problem")
            .gap(5.0)
            .padding_top(2.0)
            .color(color)
            .child(sign)
            .child(detail(tokens, why).color(color).fill_space()),
    )
}

fn space_is_gone(view: &View<'_>, target: RouteTarget) -> bool {
    matches!(target, RouteTarget::Space(space) if view.state.workspace.space(space).is_none())
}

/// Where the links go, drawn as a place.
fn target(view: &View<'_>, target: RouteTarget) -> Element {
    let tokens = &view.look.on_panel();
    let (picture, name) = place(view, target);
    row()
        .shrink(0.0)
        .max_width(200.0)
        .height(26.0)
        .gap(6.0)
        .padding_left(8.0)
        .padding_right(11.0)
        .radius(13.0)
        .fill(tokens.colors.surface)
        .child(picture)
        .child(body(tokens, name).truncate().min_width(0.0))
}

pub(super) fn place(view: &View<'_>, target: RouteTarget) -> (Element, Words) {
    let texts = view.words;
    let picto = |name| icon(name).square(16.0).shrink(0.0).decorative();
    match target {
        RouteTarget::MiniWindow => (picto("mini-window"), texts.settings_external_mini()),
        RouteTarget::ActiveSpace => (picto("window"), texts.settings_external_space()),
        RouteTarget::Space(space) => match view.state.workspace.space(space) {
            Some(space) => (glyph(&space.icon, 16.0), space.name.clone().into()),
            None => (picto("unplug"), texts.settings_space_deleted()),
        },
    }
}

fn more(view: &View<'_>, rule: &RoutingRule, place: [usize; 2]) -> Element {
    let (tokens, texts, id) = (view.look.on_panel(), view.words, rule.id);
    icon_button(&tokens, "dots", texts.settings_more_about(&rule.pattern)).popup(move || {
        let mut items = Vec::from(steps(texts, place, id, PLACE));
        let remove = MenuItem::new(
            texts.settings_engine_remove(),
            RoutingCommand::Remove(id).into(),
        );
        items.extend([MenuItem::separator(), remove.icon("trash").danger()]);
        menu(&tokens, items)
    })
}
