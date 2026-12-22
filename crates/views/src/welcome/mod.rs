//! The first launch: a few steps between dawn and noon.
//!
//! The sky fills the top of the page, in the colours of the space, and the sun climbs from one
//! step to the next. What there is to say, and to choose, stands under the horizon.

mod colors;
mod ready;
mod scene;

use crate::Element;
use crate::library::parts::{MARGIN, detail, pane_width, styled};
use crate::settings;
use crate::view::View;
use solstice_application::features::import::{WelcomeCommand, WelcomeStep};
use solstice_application::internal_page::InternalPage;
use solstice_ui::controls::{ButtonLook, TypeStyle, button};
use solstice_ui::prelude::*;
use std::borrow::Cow;

type Words = Cow<'static, str>;

pub(super) const STEPS: [WelcomeStep; 5] = [
    WelcomeStep::Hello,
    WelcomeStep::Colors,
    WelcomeStep::Import,
    WelcomeStep::Privacy,
    WelcomeStep::Ready,
];

const MEASURE: f32 = 620.0;
/// Under this width, the sentences and the buttons come closer to the edges.
const COMFORTABLE: f32 = 560.0;

const TITLE: TypeStyle = TypeStyle {
    size: 30.0,
    line_height: 38.0,
    weight: 650,
};
const SMALLER_TITLE: TypeStyle = TypeStyle {
    size: 25.0,
    line_height: 32.0,
    weight: 650,
};
const NOTE: TypeStyle = TypeStyle {
    size: 15.0,
    line_height: 23.0,
    weight: 400,
};

pub(crate) fn view(view: &View<'_>) -> Element {
    let step = view.state.welcome;
    let is_narrow = pane_width(view, InternalPage::Welcome) < COMFORTABLE;
    let margin = if is_narrow { 16.0 } else { MARGIN };
    let content = column()
        .key(("step", step as u64))
        .full_width()
        .max_width(MEASURE)
        .shrink(0.0)
        .gap(26.0)
        .child(announce(view, step, is_narrow))
        .children(choices(view, step))
        .enter(Presence::fade().slide(0.0, 18.0), motion::PANELS);
    let content = column()
        .fill_space()
        .min_height(0.0)
        .scroll_y()
        .align(Align::Center)
        .padding_x(margin)
        .padding_top(30.0)
        .padding_bottom(24.0)
        .child(content);
    column()
        .full()
        .child(scene::view(view, step))
        .child(content)
        .child(footer(view, step).padding_x(margin))
}

fn announce(view: &View<'_>, step: WelcomeStep, is_narrow: bool) -> Element {
    let words = view.words;
    let (title, note) = match step {
        WelcomeStep::Hello => (words.welcome_hello(), words.welcome_hello_note()),
        WelcomeStep::Colors => (words.welcome_colors(), words.welcome_colors_note()),
        WelcomeStep::Import => (words.welcome_import(), words.welcome_import_note()),
        WelcomeStep::Privacy => (words.welcome_privacy(), words.welcome_privacy_note()),
        WelcomeStep::Ready => (words.welcome_ready(), words.welcome_ready_note()),
    };
    let colors = view.tokens().colors;
    let size = if is_narrow { SMALLER_TITLE } else { TITLE };
    let title = styled(text(title), size, colors.text).heading(1).live();
    let note = styled(text(note), NOTE, colors.text_muted).max_width(540.0);
    column()
        .align(Align::Center)
        .gap(10.0)
        .child(title.text_align(TextAlign::Center))
        .child(note.text_align(TextAlign::Center))
}

/// What the user can do at this step. Everything can wait: each choice is in the settings too.
fn choices(view: &View<'_>, step: WelcomeStep) -> Vec<Element> {
    match step {
        WelcomeStep::Hello => Vec::new(),
        WelcomeStep::Colors => colors::view(view),
        WelcomeStep::Import => {
            let outcome = settings::import::outcome(view);
            let origins = settings::import::origins(view);
            outcome.into_iter().chain([origins]).collect()
        }
        WelcomeStep::Privacy => vec![settings::protections(view)],
        WelcomeStep::Ready => ready::view(view),
    }
}

fn footer(view: &View<'_>, step: WelcomeStep) -> Element {
    let words = view.words;
    let tokens = &view.look.on_panel();
    let quiet = |label: Words, command: WelcomeCommand| {
        button(tokens, ButtonLook::Quiet, label).on_click(command.into())
    };
    let aside = if step == WelcomeStep::Hello {
        quiet(words.welcome_skip(), WelcomeCommand::Finish).key("skip")
    } else {
        quiet(words.welcome_back(), WelcomeCommand::Back).key("back")
    };
    let (label, command) = match step {
        WelcomeStep::Hello => (words.welcome_start(), WelcomeCommand::Next),
        WelcomeStep::Ready => (words.welcome_finish(), WelcomeCommand::Finish),
        _ => (words.welcome_next(), WelcomeCommand::Next),
    };
    // The same button from the first step to the last: Enter alone goes through all of them.
    let next = button(tokens, ButtonLook::Primary, label)
        .key("next")
        .height(36.0)
        .padding_x(20.0)
        .on_click(command.into())
        .autofocus();
    // As wide as each other when there is room, never narrower than their button.
    let side = |justify: Justify| {
        let side = row().fill_space().min_width(Length::Auto);
        side.justify(justify)
    };
    let bar = row()
        .key("steps")
        .full_width()
        .max_width(MEASURE)
        .gap(12.0)
        .child(side(Justify::Start).child(aside))
        .child(progress(view, step))
        .child(side(Justify::End).child(next));
    row()
        .shrink(0.0)
        .justify(Justify::Center)
        .padding_y(18.0)
        .child(bar)
}

/// One mark for each step; that of the current one is longer.
fn progress(view: &View<'_>, current: WelcomeStep) -> Element {
    let colors = view.tokens().colors;
    let at = STEPS.iter().position(|step| *step == current).unwrap_or(0);
    let marks = STEPS.iter().enumerate().map(|(rank, step)| {
        let (width, ink) = match rank.cmp(&at) {
            std::cmp::Ordering::Less => (7.0, colors.accent.alpha(0.55)),
            std::cmp::Ordering::Equal => (24.0, colors.accent),
            std::cmp::Ordering::Greater => (7.0, colors.separator),
        };
        row()
            .key(("mark", *step as u64))
            .size(width, 7.0)
            .radius(3.5)
            .fill(ink)
            .transition(motion::ROWS)
    });
    row()
        .role(Role::ProgressIndicator)
        .label(view.words.welcome_progress(at + 1, STEPS.len()))
        .gap(7.0)
        .children(marks)
}

/// A picture, two lines, and something at the end.
fn remark(
    view: &View<'_>,
    picto: &'static str,
    title: Words,
    note: Option<Words>,
    end: Option<Element>,
) -> Element {
    let tokens = &view.look.on_panel();
    let colors = tokens.colors;
    let tile = row()
        .square(34.0)
        .shrink(0.0)
        .centered()
        .radius(17.0)
        .fill(colors.accent.alpha(0.14))
        .child(icon(picto).square(18.0).color(colors.accent).decorative());
    let title = styled(text(title), tokens.fonts.body, colors.text).weight(500);
    let words = column()
        .fill_space()
        .min_width(0.0)
        .gap(1.0)
        .child(title)
        .children(note.map(|note| detail(tokens, note)));
    row()
        .gap(14.0)
        .padding_x(14.0)
        .padding_y(11.0)
        .child(tile)
        .child(words)
        .children(end)
}
