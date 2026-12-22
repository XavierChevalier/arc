//! Colours and text.

use super::with;
use crate::Element;
use crate::look::opaque;
use crate::view::View;
use solstice_application::Command;
use solstice_domain::theme::{Rgb, WheelPosition, brand};
use solstice_domain::tweaks::{FontChoice, MAX_FONT_SCALE, MIN_FONT_SCALE, TextCase, Tweak};
use solstice_ui::controls::{select, slider, switch};
use solstice_ui::prelude::*;
use solstice_ui::scene;
use std::borrow::Cow;

const LABELS: f32 = 88.0;
const ROW: f32 = 34.0;

pub(super) fn view(view: &View<'_>, tweak: &Tweak) -> Element {
    let words = view.words;
    let colours = section(view, words.tweak_colours())
        .child(tint(view, tweak))
        .children(tweak.tint.map(|tint| hue(view, tweak, tint)))
        .child(shift(view, tweak, words.tweak_saturation(), |tweak| {
            &mut tweak.saturation
        }))
        .child(shift(view, tweak, words.tweak_brightness(), |tweak| {
            &mut tweak.brightness
        }))
        .child(shift(view, tweak, words.tweak_contrast(), |tweak| {
            &mut tweak.contrast
        }))
        .child(invert(view, tweak));
    let letters = section(view, words.tweak_text())
        .child(font(view, tweak))
        .child(case(view, tweak))
        .child(size(view, tweak));
    column()
        .scroll_y()
        .padding_x(16.0)
        .padding_bottom(16.0)
        .gap(18.0)
        .child(colours)
        .child(letters)
}

fn section(view: &View<'_>, title: Cow<'static, str>) -> Element {
    let title = text(title)
        .font(11.0, 14.0)
        .weight(600)
        .color(view.tokens().colors.text_muted)
        .heading(2)
        .margin_bottom(4.0);
    column().shrink(0.0).child(title)
}

fn setting(label: Cow<'static, str>, control: Element) -> Element {
    row()
        .height(ROW)
        .shrink(0.0)
        .gap(8.0)
        .child(
            text(label)
                .width(LABELS)
                .shrink(0.0)
                .truncate()
                .decorative(),
        )
        .child(control.fill_space().min_width(0.0))
}

// --- Colours --------------------------------------------------------------------------------------

fn tint(view: &View<'_>, tweak: &Tweak) -> Element {
    let words = view.words;
    let choices = [
        (words.tweak_no_tint(), None),
        (words.tint_ember(), Some(brand::EMBER)),
        (words.tint_dawn(), Some(brand::DAWN)),
        (words.tint_tide(), Some(brand::TIDE)),
        (words.tint_dusk(), Some(brand::DUSK)),
        (words.tint_rose(), Some(brand::ROSE)),
    ];
    let count = choices.len();
    let entrance = choices
        .iter()
        .position(|(_, color)| *color == tweak.tint)
        .unwrap_or(0);
    let swatches = choices
        .into_iter()
        .enumerate()
        .map(|(rank, (name, color))| {
            swatch(view, name, color, tweak.tint == color)
                .position(rank + 1, count)
                .skip_tab(rank != entrance)
                .on_click(with(tweak, |tweak| tweak.tint = color))
        });
    let group = row()
        .role(Role::RadioGroup)
        .label(words.tweak_tint())
        .arrow_keys(ArrowKeys::HORIZONTAL.choosing())
        .justify(Justify::SpaceBetween)
        .margin_left(-4.0)
        .children(swatches);
    setting(words.tweak_tint(), group)
}

/// A disc, inside a ring when it holds.
fn swatch(view: &View<'_>, name: Cow<'static, str>, color: Option<Rgb>, holds: bool) -> Element {
    let colors = view.tokens().colors;
    let disc = row().square(18.0).radius(9.0).centered();
    let disc = match color {
        Some(color) => disc.fill(opaque(color)),
        None => disc
            .border(1.5, colors.text_muted)
            .child(crossed_out(colors.text_muted)),
    };
    let ring = if holds {
        colors.text
    } else {
        Color::TRANSPARENT
    };
    row()
        .role(Role::RadioButton)
        .label(name.clone())
        .tooltip(name)
        .checked(holds)
        .square(26.0)
        .radius(13.0)
        .centered()
        .border(2.0, ring)
        .transition(motion::TOUCH)
        .when_hovered(|s| s.scale(1.1))
        .when_pressed(|s| s.scale(0.94))
        .when_focus_visible(|s| s.border(2.0, colors.accent))
        .child(disc)
}

fn crossed_out(color: Color) -> Element {
    custom(move |area, scene| {
        let reach = area.width * 0.3;
        let (x, y) = (area.x + area.width / 2.0, area.y + area.height / 2.0);
        scene.push(scene::Command::Stroke(scene::Stroke {
            points: [[x - reach, y + reach], [x + reach, y - reach]].into(),
            width: 1.5,
            color,
        }));
    })
    .full()
}

/// How strong and how light a colour of the strip is. What washes the page is worked out from it.
const HUE_STRENGTH: f32 = 0.8;
const HUE_LIGHTNESS: f32 = 0.75;

fn color_of_hue(degrees: f32) -> Rgb {
    let (sin, cos) = degrees.to_radians().sin_cos();
    WheelPosition::new(HUE_STRENGTH * cos, HUE_STRENGTH * sin).color(HUE_LIGHTNESS)
}

fn hue_of(color: Rgb) -> f32 {
    let place = WheelPosition::of(color);
    place.y.atan2(place.x).to_degrees().rem_euclid(360.0)
}

/// Any other colour, along a rainbow.
fn hue(view: &View<'_>, tweak: &Tweak, tint: Rgb) -> Element {
    const THUMB: f32 = 16.0;
    let colors = view.tokens().colors;
    let value = Adjustable::new(hue_of(tint), 0.0..=359.0).step(3.0);
    let rainbow = (0..=8_u8).map(|step| {
        let share = f32::from(step) / 8.0;
        (share, opaque(color_of_hue(share * 359.0)))
    });
    let thumb = row()
        .absolute()
        .left(percent(value.share() * 100.0))
        .margin_left(-THUMB / 2.0)
        .square(THUMB)
        .radius(THUMB / 2.0)
        .fill(opaque(tint))
        .border(2.5, colors.panel)
        .shadow(Shadow {
            color: colors.shadow.alpha(0.5),
            blur: 4.0,
            spread: 0.5,
            offset: [0.0, 1.0],
        })
        .transition_of([Property::Scale], motion::TOUCH)
        .when_group_hovered(|s| s.scale(1.12));
    let strip = row()
        .fill_space()
        .height(8.0)
        .radius(4.0)
        .fill(linear_gradient(90.0, rainbow));
    let edited = tweak.clone();
    let control = row()
        .label(view.words.tweak_hue())
        .adjustable(value.inset(THUMB / 2.0), move |hue| {
            with(&edited, |tweak| tweak.tint = Some(color_of_hue(hue)))
        })
        .hover_group()
        .height(24.0)
        .padding_x(THUMB / 2.0)
        .radius(8.0)
        .when_focus_visible(|s| s.border(2.0, colors.accent))
        .child(row().fill_space().child(strip).child(thumb));
    setting(view.words.tweak_hue(), control)
        .key("hue")
        .presence(Presence::fade().collapse(), motion::ROWS)
}

/// A value from -1 to 1 whose middle changes nothing.
fn shift(
    view: &View<'_>,
    tweak: &Tweak,
    label: Cow<'static, str>,
    field: fn(&mut Tweak) -> &mut f32,
) -> Element {
    let value = *field(&mut tweak.clone());
    let edited = tweak.clone();
    let shown = (value * 100.0).round() as i32;
    let control = slider(
        view.tokens(),
        label.clone(),
        Adjustable::new(value, -1.0..=1.0).step(0.05),
        move |value| with(&edited, |tweak| *field(tweak) = tidy(value)),
    );
    let sign = match shown {
        0 => "",
        1.. => "+",
        _ => "−",
    };
    let shown = format!("{sign}{}", shown.abs());
    setting(label, measured(view, control, &shown, value != 0.0))
}

/// Exactly neutral in the middle, whatever the steps add up to.
fn tidy(value: f32) -> f32 {
    (value * 100.0).round() / 100.0
}

/// A slider and its value in words.
fn measured(view: &View<'_>, slider: Element, value: &str, changed: bool) -> Element {
    let colors = view.tokens().colors;
    let color = if changed {
        colors.text
    } else {
        colors.text_muted
    };
    let shown = text(view.words.percentage(value))
        .width(46.0)
        .shrink(0.0)
        .single_line()
        .text_align(TextAlign::End)
        .color(color)
        .decorative();
    row()
        .gap(4.0)
        .margin_left(-8.0)
        .child(
            slider
                .value(view.words.percentage(value))
                .fill_space()
                .width(Length::Auto)
                .min_width(0.0),
        )
        .child(shown)
}

fn invert(view: &View<'_>, tweak: &Tweak) -> Element {
    let label = view.words.tweak_invert();
    let toggle = with(tweak, |tweak| tweak.invert = !tweak.invert);
    row()
        .height(ROW)
        .shrink(0.0)
        .child(text(label.clone()).fill_space().truncate().decorative())
        .child(switch(view.tokens(), label, tweak.invert, toggle))
}

// --- Text -----------------------------------------------------------------------------------------

fn font(view: &View<'_>, tweak: &Tweak) -> Element {
    let words = view.words;
    let choices = [
        (words.font_of_site(), FontChoice::Default),
        (words.font_sans(), FontChoice::Sans),
        (words.font_serif(), FontChoice::Serif),
        (words.font_mono(), FontChoice::Mono),
        (words.font_rounded(), FontChoice::Rounded),
    ];
    let choose = |tweak: &mut Tweak, font| tweak.font = font;
    one_of(
        view,
        words.tweak_font(),
        tweak,
        &choices,
        tweak.font,
        choose,
    )
}

fn case(view: &View<'_>, tweak: &Tweak) -> Element {
    let words = view.words;
    let choices = [
        (words.case_of_site(), TextCase::Default),
        (words.case_upper(), TextCase::Uppercase),
        (words.case_lower(), TextCase::Lowercase),
        (words.case_capitals(), TextCase::Capitalize),
    ];
    let choose = |tweak: &mut Tweak, case| tweak.text_case = case;
    one_of(
        view,
        words.tweak_case(),
        tweak,
        &choices,
        tweak.text_case,
        choose,
    )
}

fn one_of<T: Copy + PartialEq>(
    view: &View<'_>,
    label: Cow<'static, str>,
    tweak: &Tweak,
    choices: &[(Cow<'static, str>, T)],
    current: T,
    choose: impl Fn(&mut Tweak, T),
) -> Element {
    let chosen = choices.iter().position(|(_, choice)| *choice == current);
    let choices = choices.iter().map(|(name, choice)| {
        let command: Command = with(tweak, |tweak| choose(tweak, *choice));
        (name.clone(), command)
    });
    let control = select(view.tokens(), label.clone(), choices, chosen, "");
    setting(label, control)
}

fn size(view: &View<'_>, tweak: &Tweak) -> Element {
    let label = view.words.tweak_size();
    let edited = tweak.clone();
    let shown = (tweak.font_scale * 100.0).round() as i32;
    let control = slider(
        view.tokens(),
        label.clone(),
        Adjustable::new(tweak.font_scale, MIN_FONT_SCALE..=MAX_FONT_SCALE).step(0.05),
        move |scale| with(&edited, |tweak| tweak.font_scale = tidy(scale)),
    );
    setting(
        label,
        measured(view, control, &shown.to_string(), shown != 100),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Otherwise the thumb would run away from the pointer.
    #[test]
    fn the_strip_shows_the_hue_it_gave() {
        for hue in (0..359_u16).map(f32::from) {
            let shown = hue_of(color_of_hue(hue));
            let gap = (shown - hue).abs();
            assert!(gap.min(360.0 - gap) < 3.0, "{hue} became {shown}");
        }
    }
}
