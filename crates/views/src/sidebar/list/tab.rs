//! A tab.

use super::plan::Line;
use super::shell::{indented, pick, surface, title};
use crate::sidebar::face::{Face, Trouble};
use crate::sidebar::kit::Kit;
use crate::sidebar::menus;
use crate::sidebar::parts::{on_approach, small_button};
use crate::Element;
use solstice_application::Command;
use solstice_application::features::browsing::PageCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_ui::prelude::*;

pub(super) fn alone(kit: &Kit, line: &Line, face: &Face) -> Element {
    let item = face.item();
    let colors = kit.tokens.colors;
    let menu = menus::of_tab(kit, face, line.section);
    let go = pick(kit, item, TabCommand::Activate(item).into());
    let content = surface(kit, line, item, menu)
        .label(face.title.clone())
        .when_some(face.condition(kit), Element::description)
        .color(if face.loaded {
            colors.text
        } else {
            colors.text_muted
        })
        .when(!line.renaming, |row| row.on_click_with(go))
        .on_middle_click(TabCommand::Close(item).into())
        .child(face.picture(&kit.tokens, 18.0))
        .child(title(kit, line, item, &face.title))
        .when(!line.renaming, |row| {
            row.child(
                signs(kit, face)
                    .children(closing(kit, line, face)),
            )
        });
    indented(kit, line, content)
}

/// Kept tabs that sleep already have nothing more to close.
fn closing(kit: &Kit, line: &Line, face: &Face) -> Option<Element> {
    let kept = line.section.is_kept();
    let (icon, label) = if kept {
        ("moon", kit.words.sidebar_put_to_sleep())
    } else {
        ("close", kit.words.sidebar_close())
    };
    (!kept || face.loaded).then(|| {
        on_approach(small_button(&kit.tokens, icon, label))
            .key("close")
            .skip_tab(true)
            .on_click(TabCommand::Close(face.item()).into())
    })
}

/// What needs attention at the end of a row, each sign being the button that deals with it.
fn signs(kit: &Kit, face: &Face) -> Element {
    let words = kit.words;
    let colors = kit.tokens.colors;
    let reload = PageCommand::Reload {
        ignore_cache: false,
    };
    let trouble = face.trouble.map(|trouble| {
        let label = match trouble {
            Trouble::Crashed => words.sidebar_page_crashed(),
            Trouble::Failed => words.sidebar_page_failed(),
        };
        small_button(&kit.tokens, "warning", label)
            .key("trouble")
            .color(colors.danger)
            .on_click(Command::Page(face.tab, reload))
    });
    let home = face.away_from.as_ref().map(|home| {
        small_button(&kit.tokens, "home", words.sidebar_return_to(home))
            .key("home")
            .on_click(TabCommand::ReturnHome(face.tab).into())
    });
    let sound = sound(kit, face);
    let signs = [trouble, home, sound].into_iter().flatten();
    row().key("signs").shrink(0.0).children(signs.map(|sign| {
        sign.skip_tab(true)
            .presence(Presence::fade().scale(0.6), motion::TOUCH)
    }))
}

/// A speaker while something is heard, or could be.
pub(in crate::sidebar) fn sound(kit: &Kit, face: &Face) -> Option<Element> {
    let (icon, label) = match (face.muted, face.audible) {
        (true, _) => ("volume-off", kit.words.sidebar_unmute_tab()),
        (false, true) => ("volume", kit.words.sidebar_mute_tab()),
        (false, false) => return None,
    };
    let command = Command::Page(face.tab, PageCommand::ToggleMute);
    Some(
        small_button(&kit.tokens, icon, label)
            .key("sound")
            .on_click(command),
    )
}
