//! From the choices of the user to CSS and JavaScript.

use super::sheet::{Sheet, number, without_closing_tag};
use super::{FontChoice, TextCase, Tweak, in_merge_order, safe_selector, tint};

pub const MIN_FONT_SCALE: f32 = 0.5;
pub const MAX_FONT_SCALE: f32 = 3.0;

/// What to inject in the pages of a host. Empty strings when there is nothing to inject.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CompiledTweak {
    pub host: String,
    pub css: String,
    pub script: String,
}

/// Elements whose content has its own colours: inverting them twice brings them back.
const PICTURES: &str = "img,video,canvas,embed,object,iframe,svg image";
/// A picture behind text cannot be brought back without inverting the text again.
const PICTURE_BACKGROUNDS: &str = "[style*=\"background-image\"]:empty";
/// Changing the font of these would turn icons into letters.
const ICONS: &str =
    "i,[class*=\"icon\" i],[class*=\"symbol\" i],[class*=\"glyph\" i],[class*=\"fa-\"]";
const CODE: &str = "pre,code,kbd,samp,pre *,code *";
const FIELDS: &str = "input,textarea,select,[contenteditable]";

/// Compiles one tweak, enabled or not.
pub fn compile(tweak: &Tweak) -> CompiledTweak {
    let mut sheet = Sheet::default();
    if tweak.invert || tweak.tint.is_some() {
        // Most sites rely on the blank sheet of the browser, which neither filters nor blending
        // reach. `Canvas` is that same colour, in light and dark.
        sheet.default_rule("html", "background-color", "Canvas");
    }
    write_filters(&mut sheet, tweak);
    write_tint(&mut sheet, tweak);
    write_text(&mut sheet, tweak);
    // One rule each: a selector the page does not understand only loses its own rule.
    for selector in tweak.hidden.iter().filter_map(|raw| safe_selector(raw)) {
        sheet.rule(selector, &[("display", "none")]);
    }
    sheet.user_css(&tweak.css);
    CompiledTweak {
        host: tweak.host.clone(),
        css: sheet.finish(),
        script: isolated(&tweak.script),
    }
}

/// Compiles the enabled tweaks, in the order in which they must be injected.
pub fn compile_all(tweaks: &[Tweak]) -> Vec<CompiledTweak> {
    in_merge_order(tweaks)
        .into_iter()
        .map(compile)
        .filter(|compiled| !compiled.css.is_empty() || !compiled.script.is_empty())
        .collect()
}

/// A slider from -1 to 1. A value that is not a number leaves the site as it is.
fn slider(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

fn write_filters(sheet: &mut Sheet, tweak: &Tweak) {
    let saturation = slider(tweak.saturation);
    // Colours fade out completely on one side; on the other, twice as vivid is hardly visible.
    let saturation = 1.0 + saturation * if saturation > 0.0 { 2.0 } else { 1.0 };
    let brightness = 1.0 + slider(tweak.brightness) * 0.5;
    let contrast = 1.0 + slider(tweak.contrast) * 0.5;

    let mut filters = Vec::new();
    if tweak.invert {
        // Half a turn of the hues undoes what the inversion did to them: blue stays blue.
        filters.push("invert(1) hue-rotate(180deg)".to_owned());
    }
    for (name, value) in [
        ("saturate", saturation),
        ("brightness", brightness),
        ("contrast", contrast),
    ] {
        let value = number(value);
        if value != "1" {
            filters.push(format!("{name}({value})"));
        }
    }
    if filters.is_empty() {
        return;
    }
    sheet.rule("html", &[("filter", &filters.join(" "))]);
    if tweak.invert {
        let restored = [("filter", "invert(1) hue-rotate(180deg)")];
        sheet.rule(PICTURES, &restored);
        sheet.rule(PICTURE_BACKGROUNDS, &restored);
    }
}

fn write_tint(sheet: &mut Sheet, tweak: &Tweak) {
    let Some((tint, wash)) = tweak.tint.and_then(|tint| Some((tint, tint::wash(tint)?))) else {
        return;
    };
    let layer = [
        ("content", "\"\""),
        ("display", "block"),
        ("position", "fixed"),
        ("inset", "0"),
        ("z-index", "2147483647"),
        ("pointer-events", "none"),
    ];
    sheet.rule("html::before,html::after", &layer);
    sheet.rule(
        "html::before",
        &[
            ("background", &tint.to_string()),
            ("mix-blend-mode", "color"),
            ("opacity", "0.18"),
        ],
    );
    sheet.rule(
        "html::after",
        &[
            ("background", &wash.to_string()),
            ("mix-blend-mode", "multiply"),
        ],
    );
}

fn write_text(sheet: &mut Sheet, tweak: &Tweak) {
    if let Some(family) = font_family(tweak.font) {
        let code = if tweak.font == FontChoice::Mono {
            String::new()
        } else {
            format!(",{CODE}")
        };
        sheet.rule(
            &format!("body,body *:not({ICONS}{code})"),
            &[("font-family", family)],
        );
    }
    if tweak.font_scale.is_finite() {
        let scale = tweak.font_scale.clamp(MIN_FONT_SCALE, MAX_FONT_SCALE);
        if number(scale) != "1" {
            // Sites size their text in every possible unit: only zooming reaches them all.
            // Pictures are brought back to their size, so that it is text that grows.
            sheet.rule("body", &[("zoom", &number(scale))]);
            let pictures = format!("body :is({PICTURES})");
            sheet.rule(&pictures, &[("zoom", &number(1.0 / scale))]);
        }
    }
    if let Some(case) = text_transform(tweak.text_case) {
        sheet.rule(
            &format!("body,body *:not({FIELDS},{ICONS},{CODE})"),
            &[("text-transform", case)],
        );
    }
}

/// Fonts of the system: nothing is downloaded, and nothing tells the site apart.
fn font_family(font: FontChoice) -> Option<&'static str> {
    Some(match font {
        FontChoice::Default => return None,
        FontChoice::Sans => "ui-sans-serif,system-ui,\"Noto Sans\",sans-serif",
        FontChoice::Serif => "ui-serif,Charter,\"Noto Serif\",Georgia,serif",
        FontChoice::Mono => "ui-monospace,Menlo,\"DejaVu Sans Mono\",monospace",
        FontChoice::Rounded => "ui-rounded,Nunito,Quicksand,\"Varela Round\",system-ui,sans-serif",
    })
}

fn text_transform(case: TextCase) -> Option<&'static str> {
    Some(match case {
        TextCase::Default => return None,
        TextCase::Uppercase => "uppercase",
        TextCase::Lowercase => "lowercase",
        TextCase::Capitalize => "capitalize",
    })
}

/// Wraps a script in a function of its own: its variables do not clash with the ones of the
/// site, `await` works, and a failure is reported without stopping what comes next.
fn isolated(script: &str) -> String {
    if script.trim().is_empty() {
        return String::new();
    }
    let script = without_closing_tag(script, "script");
    // The line break matters: the script may end with a comment.
    format!("(async()=>{{\n{script}\n}})().catch(error=>console.error(\"Tweak:\",error));")
}

#[cfg(test)]
mod tests;
