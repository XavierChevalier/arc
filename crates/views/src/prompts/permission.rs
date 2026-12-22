//! A site asks for something the user protects: camera, location, notifications.

use super::sheet::Sheet;
use crate::Element;
use crate::stage::lettering;
use crate::view::View;
use solstice_application::features::prompts::{Answer, Prompt};
use solstice_domain::permissions::PermissionKind;
use solstice_ui::controls::ButtonLook;
use solstice_ui::prelude::*;

/// Width of a button that holds the longest answer.
const LEGIBLE: f32 = 160.0;

pub(super) fn view(
    view: &View<'_>,
    prompt: &Prompt,
    site: &str,
    permissions: &[PermissionKind],
) -> Element {
    let words = view.words;
    let sheet = Sheet::new(view, prompt, "hand", words.ask_permission(site));
    let choice = |look, words, answer| {
        let button = sheet.button(look, words, answer);
        button.fill_space().min_width(LEGIBLE)
    };
    // Side by side, or one above the other in a narrow pane.
    let pair = |answers: [Element; 2]| row().wrap().gap(8.0).children(answers);
    // Nobody is hurt by a key pressed too soon: the first answer gives nothing away.
    let refuse = choice(ButtonLook::Plain, words.ask_refuse_once(), Answer::Refuse).autofocus();
    let accept = choice(ButtonLook::Plain, words.ask_allow_once(), Answer::Accept);
    let once = pair([refuse, accept]);
    let lasting = permissions.iter().all(|wish| wish.can_be_remembered());
    let always = lasting.then(|| {
        let never = Answer::RefuseAlways;
        let never = choice(ButtonLook::Quiet, words.ask_refuse_always(), never);
        let always = Answer::AcceptAlways;
        let always = choice(ButtonLook::Quiet, words.ask_allow_always(), always);
        pair([never, always])
    });
    let answers = column().gap(4.0).child(once).children(always);
    let wishes = permissions.iter().map(|wish| line(view, *wish));
    let wishes = column().gap(8.0).children(wishes);
    sheet.body(wishes).body(answers.margin_top(4.0)).floating()
}

fn line(view: &View<'_>, permission: PermissionKind) -> Element {
    let tokens = view.tokens();
    let picto = icon(pictogram(permission)).square(18.0).shrink(0.0);
    row()
        .align(Align::Start)
        .gap(20.0)
        .padding_left(8.0)
        .child(picto.color(tokens.colors.accent).decorative())
        .child(lettering::body(tokens, view.words.permission_wish(permission)).fill_space())
}

pub(crate) const fn pictogram(permission: PermissionKind) -> &'static str {
    match permission {
        PermissionKind::Camera => "camera",
        PermissionKind::Microphone => "microphone",
        PermissionKind::ScreenCapture => "screen",
        PermissionKind::Geolocation => "map-pin",
        PermissionKind::Notifications => "bell",
        PermissionKind::ClipboardRead => "clipboard",
        PermissionKind::MidiSysex => "music",
        PermissionKind::PointerLock => "cursor",
        PermissionKind::KeyboardLock => "keyboard",
        PermissionKind::IdleDetection => "coffee",
        PermissionKind::StorageAccess => "cookie",
        PermissionKind::LocalFonts => "type",
        PermissionKind::WindowManagement => "window",
        PermissionKind::ProtectedMedia => "play",
        PermissionKind::MultipleDownloads => "download",
        PermissionKind::OpenExternalApp => "external",
    }
}
