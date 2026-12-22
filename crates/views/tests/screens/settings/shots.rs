//! NOT FOR COMMIT: pictures to look at.
use super::*;
use solstice_domain::settings::LanguagePreference;
use solstice_domain::theme::Appearance;

#[test]
fn shots() {
    let Ok(wanted) = std::env::var("SHOTS") else { return };
    let folder = "/tmp/claude-0/s/204572816370/scratchpad/settings";
    for (name, section) in [
        ("general", SettingsSection::General),
        ("appearance", SettingsSection::Appearance),
        ("spaces", SettingsSection::Spaces),
        ("search", SettingsSection::Search),
        ("links", SettingsSection::Links),
        ("shortcuts", SettingsSection::Shortcuts),
        ("privacy", SettingsSection::Privacy),
        ("downloads", SettingsSection::Downloads),
        ("about", SettingsSection::About),
    ] {
        if !wanted.split(',').any(|it| it == name) { continue; }
        for (kind, french, dark, scale) in [("en", false, false, 1.0), ("fr", true, true, 1.0), ("fr2", true, false, 2.0)] {
            if kind == "fr2" && std::env::var("BIG").is_err() { continue; }
            let mut browser = settings_page(section);
            browser.arrange(|state| {
                if french { state.settings.language = LanguagePreference::French; }
                if dark { state.settings.appearance = Appearance::Dark; }
            });
            dress(&mut browser, section, dark);
            if let Ok(notches) = std::env::var("WHEEL") {
                let fonts = solstice_ui::Fonts::embedded();
                let mut screen = crate::support::screen_with(fonts.clone(), browser).scale(scale);
                screen.ui().set_reduced_motion(true);
                screen.settle();
                screen.move_pointer(900.0, 400.0);
                let y = -notches.parse::<f32>().unwrap();
                screen.input(solstice_ui::Input::Wheel(solstice_ui::WheelDelta::Lines { x: 0.0, y }));
                screen.settle();
                crate::support::draw(&screen, &fonts, &[], scale).save(format!("{folder}/{name}-{kind}-low.png")).unwrap();
                continue;
            }
            picture(browser, scale).save(format!("{folder}/{name}-{kind}.png")).unwrap();
        }
    }
}

use solstice_application::features::spaces::{ProfileCommand, SpaceCommand};
use solstice_domain::settings::EngineDraft;

fn dress(browser: &mut Browser, section: SettingsSection, form: bool) {
    match section {
        SettingsSection::Spaces => {
            browser.send(ProfileCommand::Create { name: "Work".into() });
            browser.send(SpaceCommand::StartCreating);
            browser.send(SpaceCommand::SaveDraft);
            browser.send(SettingsCommand::Open(section));
            if form { browser.send(SettingsCommand::EditProfile(None)); }
        }
        SettingsSection::Search if form => {
            browser.send(SettingsCommand::EditEngine(None));
            browser.send(SettingsCommand::DraftEngine(EngineDraft { name: "Catalogue".into(), keyword: "w".into(), ..EngineDraft::default() }));
            browser.send(SettingsCommand::SaveEngine);
        }
        SettingsSection::Links => {
            let space = browser.state().workspace.spaces()[0].id;
            for (kind, pattern, target) in [
                (MatchKind::Host, "github.com", RouteTarget::Space(space)),
                (MatchKind::Contains, "/meetings/", RouteTarget::MiniWindow),
                (MatchKind::Regex, r"^https://.+\.example\.com/very/long/path/which/never/ends/and/goes/on", RouteTarget::ActiveSpace),
                (MatchKind::Host, "old.example.com", RouteTarget::Space(solstice_domain::ids::SpaceId(999))),
            ] {
                browser.send(RoutingCommand::Add { kind, pattern: pattern.into(), target });
            }
            if form { browser.send(SettingsCommand::EditRule(None)); browser.send(SettingsCommand::SaveRule); }
        }
        SettingsSection::Shortcuts => {
            browser.send(SettingsCommand::RemoveShortcut("reload"));
            browser.arrange(|state| state.settings.reduce_motion = true);
            browser.send(SettingsCommand::RecordShortcut("close-tab"));
            if form {
                let press = |c| KeyPress { modifiers: Modifiers::primary(Platform::Linux), key: Key::Char(c), base: None };
                browser.send(SettingsCommand::KeysPressed(press('T')));
            }
        }
        SettingsSection::Privacy => {
            browser.arrange(|state| state.settings.tracker_exceptions = vec!["example.com".into(), "journal.example".into()]);
            if form { browser.send(SettingsCommand::DraftException("a b".into())); browser.send(SettingsCommand::AddException); }
        }
        _ => {}
    }
}

use solstice_application::features::routing::RoutingCommand;
use solstice_domain::routing::{MatchKind, RouteTarget};
use solstice_domain::shortcuts::{Key, KeyPress, Modifiers, Platform};
