//! The frame around a question: over the top of the page when it can wait, in the way when the
//! page waits for the answer.

use crate::Element;
use crate::stage::lettering;
use crate::view::View;
use solstice_application::Command;
use solstice_application::features::prompts::{Answer, Prompt, PromptCommand};
use solstice_domain::ids::PromptId;
use solstice_ui::controls::{ButtonLook, Tokens, button, panel};
use solstice_ui::motion;
use solstice_ui::prelude::*;
use std::borrow::Cow;

type Written = Cow<'static, str>;

pub(super) fn answer(prompt: PromptId, answer: Answer) -> Command {
    PromptCommand { prompt, answer }.into()
}

pub(super) struct Sheet {
    tokens: Tokens,
    prompt: PromptId,
    icon: &'static str,
    ink: Color,
    title: Written,
    body: Vec<Element>,
    aside: Option<Element>,
    actions: Vec<Element>,
}

impl Sheet {
    pub(super) fn new(
        view: &View<'_>,
        prompt: &Prompt,
        icon: &'static str,
        title: Written,
    ) -> Self {
        Self {
            tokens: view.look.on_panel(),
            prompt: prompt.id,
            icon,
            ink: view.tokens().colors.text_muted,
            title,
            body: Vec::new(),
            aside: None,
            actions: Vec::new(),
        }
    }

    /// The colour of the icon, when the question deserves more attention than usual.
    pub(super) fn ink(mut self, ink: Color) -> Self {
        self.ink = ink;
        self
    }

    pub(super) fn body(mut self, element: Element) -> Self {
        self.body.push(element);
        self
    }

    /// An answer that holds for the next times too, away from the usual ones.
    pub(super) fn aside(mut self, words: Written, reply: Answer) -> Self {
        let button = self.button(ButtonLook::Quiet, words, reply);
        // Its words, and not its edge, line up with those above.
        let button = button.padding_x(10.0).margin_left(-10.0);
        self.aside = Some(button.color(self.tokens.colors.text_muted));
        self
    }

    /// The most likely answer comes last.
    pub(super) fn action(mut self, button: Element) -> Self {
        self.actions.push(button);
        self
    }

    pub(super) fn button(&self, look: ButtonLook, words: Written, reply: Answer) -> Element {
        let button = button(&self.tokens, look, words);
        button.on_click(answer(self.prompt, reply))
    }

    /// Hangs from the top of the page, which can still be used.
    pub(super) fn floating(self) -> Element {
        let away = Presence::fade().slide(0.0, -16.0).scale(0.97);
        let card = self.card(420.0);
        // The row comes and goes, and the card with it: inside, it would appear at once.
        row()
            .absolute()
            .top(12.0)
            .left(12.0)
            .right(12.0)
            .max_height(percent(94.0))
            .align(Align::Start)
            .justify(Justify::Center)
            .transform_origin(0.5, 0.0)
            .presence(away, motion::PANELS)
            .child(card)
    }

    /// Covers the page until an answer comes. `finish` adds what the frame does not know about.
    pub(super) fn modal(self, finish: impl FnOnce(Element) -> Element) -> Element {
        let scrim = self.tokens.colors.scrim;
        let away = Presence::fade().scale(0.95).slide(0.0, 8.0).with_parent();
        let card = self.card(400.0).focus_trap();
        column()
            .absolute()
            .inset(0.0)
            .centered()
            .padding(16.0)
            .fill(scrim)
            .presence(Presence::fade(), motion::FADE)
            .child(finish(card).presence(away, motion::PANELS))
    }

    fn card(self, width: f32) -> Element {
        let tokens = &self.tokens;
        let emblem = row()
            .square(34.0)
            .shrink(0.0)
            .centered()
            .radius(17.0)
            .fill(self.ink.alpha(0.14))
            .decorative()
            .child(icon(self.icon).square(18.0).color(self.ink));
        // The name of a site is never cut: its end is what matters.
        let title = lettering::title(tokens, self.title.clone()).heading(1);
        let head = row()
            .align(Align::Center)
            .gap(12.0)
            .child(emblem)
            .child(title.fill_space().max_lines(4));
        let body = column()
            .gap(10.0)
            .shrink(1.0)
            .min_height(0.0)
            .scroll_y()
            .children(self.body);
        let actions = (!self.actions.is_empty()).then(|| {
            let usual = row().wrap().gap(8.0).justify(Justify::End);
            let usual = usual.margin_left(Length::Auto).children(self.actions);
            let actions = row().wrap().gap(8.0).margin_top(4.0);
            actions.children(self.aside).child(usual)
        });
        panel(tokens)
            .role(Role::AlertDialog)
            .label(self.title)
            .on_escape(answer(self.prompt, Answer::Refuse))
            .width(width)
            .max_width(percent(100.0))
            .max_height(percent(100.0))
            .padding(16.0)
            .gap(12.0)
            .child(head)
            .child(body)
            .children(actions)
    }
}

/// Words that come from the page, set apart from those of the browser.
pub(super) fn quoted(view: &View<'_>, words: Element) -> Element {
    let tokens = view.look.on_panel();
    column()
        .padding_x(12.0)
        .padding_y(9.0)
        .radius(tokens.shapes.control_radius)
        .fill(tokens.colors.surface)
        .shrink(0.0)
        .child(words)
}
