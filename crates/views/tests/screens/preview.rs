//! Temporary.
use crate::support::{crop, draw, screen};
use solstice_application::Documents;
use solstice_application::features::tweaks::{TweakCommand, TweakPanel};
use solstice_domain::ids::TweakId;
use solstice_domain::settings::{LanguagePreference, Settings};
use solstice_domain::theme::brand;
use solstice_domain::tweaks::Tweak;
use solstice_testkit::browser::Browser;
use solstice_ui::Fonts;

pub(crate) fn shoot(
    browser: Browser,
    name: &str,
    scale: f32,
    area: Option<solstice_domain::geometry::Rect>,
) {
    let fonts = Fonts::embedded();
    let pages = browser.engine().open_pages();
    let mut screen = screen(browser).scale(scale);
    screen.settle();
    let image = draw(&screen, &fonts, &pages, scale);
    let image = area.map_or(image.clone(), |area| crop(&image, area, scale));
    image
        .save(format!(
            "/tmp/claude-0/s/204572816370/scratchpad/boards/out/{name}.png"
        ))
        .unwrap();
}

fn settings(french: bool, dark: bool) -> Settings {
    let mut settings = Settings::default();
    settings.language = if french {
        LanguagePreference::French
    } else {
        LanguagePreference::English
    };
    if dark {
        settings.appearance = solstice_domain::theme::Appearance::Dark;
    }
    settings
}

#[test]
fn tweaks() {
    for (french, dark) in [(false, false), (true, true)] {
        for (panel, name) in [
            (TweakPanel::Look, "look"),
            (TweakPanel::Hidden, "hidden"),
            (TweakPanel::Code, "code"),
        ] {
            let mut tweak = Tweak::new(TweakId(9), "news.example.com");
            tweak.tint = Some(brand::DAWN);
            tweak.saturation = -0.3;
            tweak.brightness = 0.15;
            tweak.hidden = vec![
                ".cookie-banner".into(),
                "aside > .newsletter-signup:nth-child(3)".into(),
                "#comments".into(),
            ];
            tweak.css = "article {\n  max-width: 40rem;\n  margin: auto;\n}\n".into();
            let mut browser = Browser::with_documents(Documents {
                settings: settings(french, dark),
                tweaks: vec![tweak],
                ..Documents::default()
            });
            let tab = browser.open("https://news.example.com/");
            browser.send(TweakCommand::Edit(tab));
            browser.send(TweakCommand::ShowPanel(panel));
            if panel == TweakPanel::Code {
                browser.send(TweakCommand::WriteScript("document.title = 'Hi'".into()));
            }
            let area = browser.state().layout(browser.window()).side_panel.unwrap();
            shoot(
                browser,
                &format!("tweaks-{name}-{}", if french { "fr" } else { "en" }),
                2.0,
                Some(area),
            );
        }
    }
}
