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
            picture(browser, scale).save(format!("{folder}/{name}-{kind}.png")).unwrap();
        }
    }
}
