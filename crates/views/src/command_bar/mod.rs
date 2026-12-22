//! The field to type in, and its suggestions.

mod dawn;
mod keys;
mod legend;
mod pictogram;
mod rows;
mod signs;

use crate::Element;
use crate::view::View;
use keys::{Held, command_of};
use solstice_application::Command;
use solstice_application::features::command_bar::{CommandBar, CommandBarCommand};
use solstice_domain::omnibox::CommandBarMode;
use solstice_ui::controls::shortcut_hint;
use solstice_ui::prelude::*;
use std::borrow::Cow;

const WIDTH: f32 = 640.0;
const FIELD: f32 = 56.0;
/// The rows are inset by this much: their corners follow those of the panel.
const INSET: f32 = 6.0;
const RADIUS: f32 = 15.0;

/// Where the panel hangs, in the window.
#[derive(Clone, Copy)]
struct Place {
    left: f32,
    top: f32,
    width: f32,
    /// How far down it may reach.
    height: f32,
}

impl Place {
    fn over(view: &View<'_>) -> Self {
        const MARGIN: f32 = 24.0;
        let card = view.layout.card;
        let width = WIDTH.min(card.width - 2.0 * MARGIN).max(0.0);
        let top = (card.height * 0.16).clamp(MARGIN / 2.0, 132.0);
        Self {
            left: card.x + (card.width - width) / 2.0,
            top: card.y + top,
            width,
            height: (card.height - top - MARGIN).max(0.0),
        }
    }
}

pub(crate) fn view(view: &View<'_>, bar: &CommandBar) -> Element {
    let place = Place::over(view);
    column()
        .key("command-bar")
        .absolute()
        .inset(0.0)
        .exit(Presence::fade(), motion::FADE)
        .child(behind(view))
        .child(dawn::halo(view, place))
        .child(panel(view, bar, place))
}

/// Calms the page down, and takes the press that closes the bar: the page must not get it too.
fn behind(view: &View<'_>) -> Element {
    row()
        .key("behind")
        .absolute()
        .inset(0.0)
        .fill(view.tokens().colors.scrim.alpha(0.3))
        .on_press(CommandBarCommand::Close.into())
        .enter(Presence::fade().with_parent(), motion::FADE)
}

fn panel(view: &View<'_>, bar: &CommandBar, place: Place) -> Element {
    let colors = view.tokens().colors;
    let send = |command: CommandBarCommand| Command::CommandBar(command);
    let below = place.height - FIELD - legend::HEIGHT;
    let next = if bar.offered_engine(view.state).is_some() {
        CommandBarCommand::PickEngine
    } else {
        CommandBarCommand::SelectNext
    };
    column()
        .key("panel")
        .absolute()
        .left(place.left)
        .top(place.top)
        .width(place.width)
        .radius(RADIUS)
        .fill(colors.panel)
        .border(1.0, colors.separator)
        .shadow(Shadow {
            color: colors.shadow,
            blur: 48.0,
            spread: 0.0,
            offset: [0.0, 18.0],
        })
        .role(Role::Dialog)
        .label(title(view, bar.mode))
        .focus_trap()
        .on_escape(send(CommandBarCommand::Close))
        .on_key(Key::ArrowDown, send(CommandBarCommand::SelectNext))
        .on_key(Key::ArrowUp, send(CommandBarCommand::SelectPrevious))
        .on_key(Key::Tab, send(next))
        .on_key(
            (Modifiers::SHIFT, Key::Tab),
            send(CommandBarCommand::SelectPrevious),
        )
        .transform_origin(0.5, 0.0)
        .presence(
            Presence::fade().scale(0.97).slide(0.0, 12.0).with_parent(),
            motion::PANELS,
        )
        .child(dawn::horizon(view))
        .child(field_row(view, bar))
        .child(rows::view(view, bar, below))
        .children(legend::view(view, bar, place.width))
}

fn title(view: &View<'_>, mode: CommandBarMode) -> Cow<'static, str> {
    match mode {
        CommandBarMode::NewTab => view.words.bar_title_new_tab(),
        CommandBarMode::EditAddress => view.words.bar_title_edit_address(),
        CommandBarMode::AddSplit => view.words.bar_title_add_split(),
        CommandBarMode::Actions => view.words.bar_title_actions(),
    }
}

fn field_row(view: &View<'_>, bar: &CommandBar) -> Element {
    let tokens = view.tokens();
    row()
        .height(FIELD)
        .shrink(0.0)
        .padding_x(18.0)
        .gap(12.0)
        .child(match picked_engine(view, bar) {
            Some(name) => engine_badge(view, name),
            None => icon(mode_icon(bar.mode))
                .key("mode")
                .square(20.0)
                .shrink(0.0)
                .color(tokens.colors.text_muted)
                .decorative(),
        })
        .child(field(view, bar))
        .children(engine_offer(view, bar))
}

const fn mode_icon(mode: CommandBarMode) -> &'static str {
    match mode {
        CommandBarMode::NewTab => "search",
        CommandBarMode::EditAddress => "globe",
        CommandBarMode::AddSplit => "split-right",
        CommandBarMode::Actions => "bolt",
    }
}

fn picked_engine<'a>(view: &View<'a>, bar: &CommandBar) -> Option<&'a str> {
    let engine = view.state.settings.engine(bar.engine.as_deref()?)?;
    Some(&engine.name)
}

fn field(view: &View<'_>, bar: &CommandBar) -> Element {
    let colors = view.tokens().colors;
    let fonts = view.tokens().fonts;
    let keys = Held::of(view);
    let hint = match (picked_engine(view, bar), bar.mode) {
        (Some(engine), _) => view.words.bar_hint_engine(engine),
        (None, CommandBarMode::AddSplit) => view.words.bar_hint_add_split(),
        (None, CommandBarMode::Actions) => view.words.bar_hint_actions(),
        (None, _) => view.words.bar_hint_new_tab(),
    };
    let usual = command_of(None, bar.usual_disposition());
    let field = text_field(bar.text.clone())
        .placeholder(hint)
        .completion(bar.completion().unwrap_or_default())
        .select_all_on_focus()
        .on_change(|text| CommandBarCommand::SetText(text).into())
        .on_submit(move |_| usual.clone())
        .hint_color(colors.text_muted)
        .selection_color(colors.accent.alpha(0.3))
        .caret_color(colors.accent)
        .element()
        // Another mode is another field: it selects its text again.
        .key(("field", bar.mode as u64))
        .label(title(view, bar.mode))
        .font(fonts.title.size, fonts.title.line_height)
        .color(colors.text)
        .fill_space()
        .min_width(0.0)
        .autofocus();
    let field = keys
        .dispositions()
        .into_iter()
        .fold(field, |field, (chord, wanted)| {
            field.on_key(chord, command_of(None, wanted))
        });
    let field = match rows::forgettable(bar) {
        Some(index) => field.on_key(
            (Modifiers::SHIFT, Key::Delete),
            CommandBarCommand::Forget(index).into(),
        ),
        None => field,
    };
    field.when(bar.text.is_empty() && bar.engine.is_some(), |field| {
        field.on_key(Key::Backspace, CommandBarCommand::DropEngine.into())
    })
}

/// The engine picked with Tab. A click puts it away.
fn engine_badge(view: &View<'_>, name: &str) -> Element {
    let tokens = view.tokens();
    let colors = tokens.colors;
    let drop = view.words.bar_drop_engine(name);
    row()
        .key("engine")
        .role(Role::Button)
        .label(drop.clone())
        .tooltip(drop)
        .skip_tab(true)
        .height(28.0)
        .shrink(0.0)
        .max_width(percent(45.0))
        .padding_left(8.0)
        .padding_right(11.0)
        .margin_left(-6.0)
        .gap(6.0)
        .radius(14.0)
        .fill(colors.accent)
        .color(colors.on_accent)
        .font(tokens.fonts.body.size, tokens.fonts.body.line_height)
        .weight(500)
        .transition(motion::TOUCH)
        .when_pressed(|s| s.scale(0.97))
        .enter(Presence::fade().scale(0.8), motion::ROWS)
        .on_click(CommandBarCommand::DropEngine.into())
        .child(icon("search").square(16.0).shrink(0.0).decorative())
        .child(text(name.to_owned()).truncate())
}

/// The keyword of an engine is typed: Tab picks it.
fn engine_offer(view: &View<'_>, bar: &CommandBar) -> Option<Element> {
    let tokens = view.tokens();
    let engine = bar.offered_engine(view.state)?;
    Some(
        row()
            .key("offer")
            .shrink(0.0)
            .gap(7.0)
            .font(tokens.fonts.body.size, tokens.fonts.body.line_height)
            .color(tokens.colors.text_muted)
            .presence(Presence::fade().slide(8.0, 0.0), motion::ROWS)
            .child(shortcut_hint(tokens, keys::cap(view, "Tab")))
            .child(text(view.words.bar_offer_engine(&engine.name)).single_line()),
    )
}
