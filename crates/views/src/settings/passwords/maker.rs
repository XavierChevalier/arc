//! A new password, strong enough for anything, made to measure.

use super::secret;
use crate::Element;
use crate::library::parts::{detail, group};
use crate::view::View;
use solstice_application::Command;
use solstice_application::features::passwords::PasswordCommand;
use solstice_domain::credentials::PasswordRecipe;
use solstice_ui::controls::{ButtonLook, button, checkbox, icon_button, slider, with_icon};
use solstice_ui::prelude::*;

/// The slider stops there: few sites take more, and each step stays easy to reach.
const LONGEST: usize = 64;

pub(super) fn view(view: &View<'_>) -> Option<Element> {
    let password = view.state.vault.generated.as_ref()?;
    let words = view.words;
    let tokens = &view.look.on_panel();
    let paper = row()
        .label(words.vault_made_label())
        .role(Role::Group)
        // Two lines: the longest password hardly moves what is below.
        .min_height(72.0)
        .centered()
        .padding_x(16.0)
        .padding_y(12.0)
        .radius(tokens.shapes.control_radius)
        .fill(tokens.colors.panel)
        .border(1.0, tokens.colors.separator)
        .child(secret::characters(tokens, password).text_align(TextAlign::Center));
    let card = group(view)
        .gap(16.0)
        .padding(16.0)
        .child(header(view))
        .child(paper)
        .child(recipe(view))
        .child(buttons(view));
    Some(
        column()
            .key("maker")
            .child(card)
            .presence(Presence::fade().slide(0.0, -8.0).collapse(), motion::PANELS),
    )
}

fn header(view: &View<'_>) -> Element {
    let words = view.words;
    let tokens = &view.look.on_panel();
    let title = text(words.vault_made())
        .font(15.0, 20.0)
        .weight(600)
        .color(tokens.colors.text)
        .heading(2);
    let words = column()
        .fill_space()
        .gap(3.0)
        .child(title)
        .child(detail(tokens, words.vault_made_note()));
    let close = icon_button(tokens, "close", view.words.vault_made_close())
        .on_click(PasswordCommand::Hide.into());
    row()
        .align(Align::Start)
        .gap(12.0)
        .child(words)
        .child(close)
}

fn recipe(view: &View<'_>) -> Element {
    let words = view.words;
    let tokens = &view.look.on_panel();
    let recipe = view.state.vault.recipe;
    let range = PasswordRecipe::MIN_LENGTH as f32..=LONGEST as f32;
    let length = Adjustable::new(recipe.length as f32, range).step(1.0);
    let length = slider(tokens, words.vault_length(), length, move |length| {
        let length = length.round() as usize;
        PasswordCommand::ChangeRecipe(PasswordRecipe { length, ..recipe }).into()
    });
    let count = detail(tokens, words.vault_characters(recipe.length))
        .width(92.0)
        .shrink(0.0)
        .text_align(TextAlign::End);
    let length = row()
        .gap(12.0)
        .child(
            detail(tokens, words.vault_length())
                .weight(500)
                .decorative(),
        )
        .child(length.fill_space())
        .child(count);
    column().gap(14.0).child(length).child(ingredients(view))
}

fn ingredients(view: &View<'_>) -> Element {
    let words = view.words;
    let tokens = &view.look.on_panel();
    let recipe = view.state.vault.recipe;
    let kinds = [
        (
            words.vault_lowercase(),
            recipe.lowercase,
            toggled(recipe, |r| &mut r.lowercase),
        ),
        (
            words.vault_uppercase(),
            recipe.uppercase,
            toggled(recipe, |r| &mut r.uppercase),
        ),
        (
            words.vault_digits(),
            recipe.digits,
            toggled(recipe, |r| &mut r.digits),
        ),
        (
            words.vault_symbols(),
            recipe.symbols,
            toggled(recipe, |r| &mut r.symbols),
        ),
    ];
    let wanted = kinds.iter().filter(|(_, is_wanted, _)| *is_wanted).count();
    let boxes = kinds.into_iter().map(|(name, is_wanted, toggle)| {
        // A password is made of something.
        checkbox(tokens, name, is_wanted, toggle).disabled(is_wanted && wanted == 1)
    });
    let readable = checkbox(
        tokens,
        words.vault_no_lookalikes(),
        recipe.avoid_lookalikes,
        toggled(recipe, |r| &mut r.avoid_lookalikes),
    );
    row()
        .wrap()
        .gap_x(20.0)
        .gap_y(8.0)
        .children(boxes)
        .child(readable)
}

fn toggled(
    mut recipe: PasswordRecipe,
    part: impl FnOnce(&mut PasswordRecipe) -> &mut bool,
) -> Command {
    let part = part(&mut recipe);
    *part = !*part;
    PasswordCommand::ChangeRecipe(recipe).into()
}

fn buttons(view: &View<'_>) -> Element {
    let words = view.words;
    let tokens = &view.look.on_panel();
    let another = button(tokens, ButtonLook::Plain, words.vault_another())
        .on_click(PasswordCommand::Generate.into());
    let copy = button(tokens, ButtonLook::Primary, words.vault_made_copy())
        .on_click(PasswordCommand::CopyGenerated.into());
    row()
        .justify(Justify::End)
        .gap(8.0)
        .child(with_icon(tokens, another, "reload"))
        .child(with_icon(tokens, copy, "copy"))
}
