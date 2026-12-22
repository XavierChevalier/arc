//! NOT FOR COMMIT: pictures to look at.

use super::*;
use std::path::PathBuf;

pub(crate) fn wanted(name: &str) -> Option<PathBuf> {
    let wanted = std::env::var("SHOTS").ok()?;
    wanted
        .split(',')
        .any(|it| name.starts_with(it))
        .then(|| PathBuf::from("/tmp/claude-0/s/204572816370/scratchpad/library"))
}

/// Draws a page in every light.
pub(crate) fn shoot(name: &str, make: impl Fn() -> Browser) {
    let Some(folder) = wanted(name) else { return };
    let kinds = std::env::var("KINDS").unwrap_or_else(|_| "en,frdark".into());
    for (kind, french, dark, scale) in [
        ("en", false, false, 1.0),
        ("fr", true, false, 1.0),
        ("dark", false, true, 1.0),
        ("frdark", true, true, 1.0),
        ("fr2", true, false, 2.0),
        ("endark2", false, true, 2.0),
    ] {
        if !kinds.split(',').any(|it| it == kind) {
            continue;
        }
        let mut browser = make();
        if french {
            in_french(&mut browser);
        }
        if dark {
            at_night(&mut browser);
        }
        card(browser, scale)
            .save(folder.join(format!("{name}-{kind}.png")))
            .unwrap();
    }
}

#[test]
fn shots_library() {
    for section in ["archive", "history", "downloads"] {
        for full in [true, false] {
            let kind = if full { "full" } else { "empty" };
            shoot(&format!("library-{section}-{kind}"), || {
                let mut browser = Browser::new();
                if full {
                    archive::fill(&mut browser);
                    downloads::fill(&mut browser);
                }
                if section == "history" {
                    history::open(&mut browser, if full { 12 } else { 0 }, false);
                    return browser;
                }
                visit(&mut browser, &format!("solstice://library/{section}"));
                browser
            });
        }
    }
}
