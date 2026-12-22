//! Coming from another browser, and leaving for one. The welcome page shows the same pieces.

mod found;

pub(crate) use found::outcome;

use super::parts::{Group, line, page, setting};
use crate::Element;
use crate::library::parts::{SiteIcon, body, detail};
use crate::view::View;
use solstice_application::features::import::{ImportCommand, ImportSource};
use solstice_application::internal_page::SettingsSection;
use solstice_ui::controls::{ButtonLook, button, progress_ring};
use solstice_ui::prelude::*;

pub(super) fn view(view: &View<'_>) -> Element {
    let words = view.words;
    let tokens = &view.look.on_panel();
    let export = button(tokens, ButtonLook::Plain, words.import_export_action())
        .on_click(ImportCommand::Export.into());
    let export = Group::untitled().row(setting(
        view,
        words.import_export(),
        Some(words.import_export_note()),
        export,
    ));
    let groups = outcome(view)
        .into_iter()
        .chain([origins(view), export.element(view)]);
    page(view, SettingsSection::Import, Vec::new(), groups)
}

/// Where data can come from: the browsers of this computer, or a file.
pub(crate) fn origins(view: &View<'_>) -> Element {
    let words = view.words;
    let import = &view.state.import;
    let browsers = match import.sources.as_deref() {
        Some([]) => vec![none(view)],
        Some(sources) => sources.iter().map(|source| browser(view, source)).collect(),
        None => vec![looking(view)],
    };
    let tokens = &view.look.on_panel();
    let choose = button(tokens, ButtonLook::Plain, words.import_choose_file())
        .disabled(import.reading)
        .on_click(ImportCommand::ChooseFile.into());
    let file = setting(
        view,
        words.import_from_file(),
        Some(words.import_from_file_note()),
        choose,
    );
    Group::new(words.import_from_browsers())
        .rows(browsers)
        .row(file.key("file"))
        .element(view)
}

fn looking(view: &View<'_>) -> Element {
    let words = view.words.import_looking();
    let tokens = &view.look.on_panel();
    line()
        .key("looking")
        .gap_x(12.0)
        .child(progress_ring(tokens, words.clone(), None).square(18.0))
        .child(detail(tokens, words).decorative())
        .presence(Presence::fade().collapse(), motion::ROWS)
}

fn none(view: &View<'_>) -> Element {
    let tokens = &view.look.on_panel();
    let again = button(tokens, ButtonLook::Quiet, view.words.import_look_again())
        .on_click(ImportCommand::LookForBrowsers.into());
    line()
        .key("none")
        .child(detail(tokens, view.words.import_no_browser()).fill_space())
        .child(again)
        .presence(Presence::fade().collapse(), motion::ROWS)
}

fn browser(view: &View<'_>, source: &ImportSource) -> Element {
    let words = view.words;
    let tokens = &view.look.on_panel();
    let names = column()
        .fill_space()
        .min_width(0.0)
        .gap(1.0)
        .child(body(tokens, source.name.clone()).weight(500).truncate())
        .child(detail(tokens, words.import_contents(source.format)));
    let bring = button(tokens, ButtonLook::Plain, words.import_action())
        .label(words.import_action_from(&source.name))
        .disabled(view.state.import.reading)
        .on_click(ImportCommand::From(source.path.clone()).into());
    line()
        .key(("browser", source.path.display().to_string()))
        .gap_x(12.0)
        .child(SiteIcon::new(view, None, &source.name).element(28.0))
        .child(names)
        .child(bring)
        .presence(Presence::fade().collapse(), motion::ROWS)
}
