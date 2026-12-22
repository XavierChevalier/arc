//! Every tweak, with its site and whether it applies.

use super::parts::{self, SiteIcon, focus_ring};
use crate::Element;
use crate::tweaks::delete_button;
use crate::view::View;
use solstice_application::features::tweaks::TweakCommand;
use solstice_domain::tweaks::Tweak;
use solstice_ui::controls::{ButtonLook, button, icon_button, switch, with_icon};
use solstice_ui::prelude::*;

const HEIGHT: f32 = 58.0;

pub(super) fn view(view: &View<'_>) -> Element {
    let words = view.words;
    let look = button(view.tokens(), ButtonLook::Quiet, words.paste_tweak());
    let import = with_icon(view.tokens(), look, "clipboard")
        .key("import")
        .tooltip(words.paste_tweak_hint())
        .on_click(TweakCommand::Import.into());
    let mut tweaks: Vec<&Tweak> = view.state.tweaks.iter().collect();
    let content = if tweaks.is_empty() {
        let (title, hint) = (words.no_tweaks(), words.tweaks_explained());
        parts::empty_page(view, "brush", title, hint)
    } else {
        // Those of a site together, in the order in which they apply.
        tweaks.sort_by(|a, b| (&a.host, a.id).cmp(&(&b.host, b.id)));
        let rows = tweaks.into_iter().map(|tweak| item(view, tweak));
        let list = column().role(Role::List).children(rows);
        column().scroll_y().child(
            parts::measured(list)
                .shrink(0.0)
                .padding_top(4.0)
                .padding_bottom(48.0),
        )
    };
    parts::page(view, words.library_tweaks(), vec![import], content)
}

fn item(view: &View<'_>, tweak: &Tweak) -> Element {
    let (tokens, words) = (view.tokens(), view.words);
    let colors = tokens.colors;
    let address = format!("https://{}/", tweak.host);
    // Off: fainter, but as readable.
    let (ink, strength) = if tweak.enabled {
        (colors.text, 1.0)
    } else {
        (colors.text_muted, 0.5)
    };
    let icon = SiteIcon::new(view, None, &address)
        .element(28.0)
        .transition(motion::TOUCH)
        .opacity(strength);
    let name = shown_name(view, tweak);
    let mut details = changes(view, tweak);
    // Until the user finds a better one, the site is the name.
    if name != tweak.host {
        details = format!("{} · {details}", tweak.host);
    }
    let about = column()
        .fill_space()
        .min_width(0.0)
        .gap(1.0)
        .child(
            parts::body(tokens, name.clone())
                .weight(500)
                .color(ink)
                .truncate(),
        )
        .child(parts::detail(tokens, details.clone()).truncate());
    let edit = row()
        .key("edit")
        .role(Role::Button)
        .label(words.edit_tweak(&name))
        .description(details)
        .fill_space()
        .min_width(0.0)
        .full_height()
        .gap(12.0)
        .padding_x(parts::INDENT)
        .radius(11.0)
        .cursor(Cursor::Pointer)
        .on_click(TweakCommand::EditTweak(tweak.id).into())
        .child(icon)
        .child(about);
    let share = icon_button(tokens, "copy", words.copy_tweak())
        .key("share")
        .on_click(TweakCommand::Export(tweak.id).into());
    let applies = switch(
        tokens,
        words.tweak_applies(&name),
        tweak.enabled,
        TweakCommand::Toggle(tweak.id).into(),
    );
    row()
        .key(("tweak", tweak.id.0))
        .role(Role::ListItem)
        .label(name)
        .hover_group()
        .height(HEIGHT)
        .shrink(0.0)
        .gap(2.0)
        .padding_right(12.0)
        .radius(11.0)
        .transition(motion::TOUCH)
        .when_hovered(|s| s.fill(colors.hover))
        .glide(motion::ROWS)
        .presence(Presence::fade(), motion::ROWS)
        .child(focus_ring(tokens, edit))
        .child(parts::on_demand(tokens, share))
        .child(parts::on_demand(tokens, delete_button(view, tweak)).key("delete"))
        .child(applies.margin_left(10.0))
}

fn shown_name(view: &View<'_>, tweak: &Tweak) -> String {
    let name = tweak.name.trim();
    if name.is_empty() {
        view.words.tweaks_of(&tweak.host).into_owned()
    } else {
        name.to_owned()
    }
}

/// What it does, in a few words.
fn changes(view: &View<'_>, tweak: &Tweak) -> String {
    let words = view.words;
    let neutral = Tweak::new(tweak.id, tweak.host.clone());
    let colours = tweak.tint.is_some()
        || tweak.invert
        || [tweak.saturation, tweak.brightness, tweak.contrast]
            .iter()
            .any(|shift| shift.abs() > f32::EPSILON);
    let letters = tweak.font != neutral.font
        || tweak.text_case != neutral.text_case
        || (tweak.font_scale - neutral.font_scale).abs() > f32::EPSILON;
    let parts = [
        colours.then(|| words.changes_colours()),
        letters.then(|| words.changes_letters()),
        match tweak.hidden.len() {
            0 => None,
            1 => Some(words.hides_one()),
            count => Some(words.hides_many(count)),
        },
        (!tweak.css.trim().is_empty()).then(|| words.has_styles()),
        (!tweak.script.trim().is_empty()).then(|| words.has_script()),
    ];
    let parts: Vec<_> = parts.into_iter().flatten().collect();
    if parts.is_empty() {
        words.changes_nothing().into_owned()
    } else {
        parts.join(", ")
    }
}
