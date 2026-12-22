//! How the colours fall on the window: strength, grain, direction, and day or night.

use super::Editor;
use super::wheel::dot;
use crate::Element;
use crate::stage::lettering;
use solstice_domain::theme::Appearance;
use solstice_ui::controls::{segmented, slider};
use solstice_ui::prelude::*;
use solstice_ui::scene::Border;

const DIAL: f32 = 48.0;
const SUN: f32 = 12.0;
/// In degrees. Fingers are not more precise than that, and right angles are easy to find.
const NOTCH: f32 = 5.0;
const KEY_STEP: f32 = 15.0;

pub(super) fn view(editor: &Editor<'_>) -> Element {
    let words = editor.view.words;
    let theme = &editor.draft.theme;
    let share = |value: f32| Adjustable::new(value, 0.0..=1.0);
    let strength = slider(
        &editor.tokens,
        words.space_intensity(),
        share(theme.intensity),
        editor.changing(|draft, value| draft.theme.intensity = value),
    );
    let grain = slider(
        &editor.tokens,
        words.space_grain(),
        share(theme.grain),
        editor.changing(|draft, value| draft.theme.grain = value),
    );
    let looks = [Appearance::Auto, Appearance::Light, Appearance::Dark];
    let names = [
        words.space_appearance_auto(),
        words.space_appearance_light(),
        words.space_appearance_dark(),
    ];
    let choices = names.into_iter().zip(looks);
    let choices =
        choices.map(|(name, look)| (name, editor.with(|draft| draft.theme.appearance = look)));
    let chosen = looks.iter().position(|look| *look == theme.appearance);
    let appearance = segmented(
        &editor.tokens,
        words.space_appearance(),
        choices,
        chosen.unwrap_or_default(),
    );
    column()
        .shrink(0.0)
        .gap(8.0)
        .child(editor.setting(words.space_intensity(), strength))
        .child(editor.setting(words.space_grain(), grain))
        .child(editor.setting(words.space_appearance(), appearance))
}

/// The sky in small, with a sun on its rim: where it stands is where the last colour goes.
pub(super) fn direction(editor: &Editor<'_>) -> Element {
    let words = editor.view.words;
    let name = words.space_angle();
    row()
        .shrink(0.0)
        .gap(12.0)
        .child(dial(editor).label(name.clone()).tooltip(name.clone()))
        .child(
            lettering::body(&editor.tokens, name)
                .fill_space()
                .decorative(),
        )
}

fn dial(editor: &Editor<'_>) -> Element {
    let colors = editor.tokens.colors;
    let angle = editor.draft.theme.angle;
    let turn = editor.changing(|draft, angle| draft.theme.angle = angle);
    let press = editor.changing(|draft, angle| draft.theme.angle = angle);
    let step = |by: f32| editor.with(|draft| draft.theme.angle = (angle + by).rem_euclid(360.0));
    let sun = custom(move |rect, scene| {
        let [x, y] = rect.center();
        let (sin, cos) = angle.to_radians().sin_cos();
        let reach = rect.width / 2.0;
        let border = Border {
            width: 2.5,
            color: Color::WHITE,
        };
        let center = [x + sin * reach, y - cos * reach];
        scene.push(dot(center, SUN + 2.0, Color::BLACK.alpha(0.2), None));
        scene.push(dot(center, SUN, colors.accent, Some(border)));
    });
    row()
        .square(DIAL)
        .margin(SUN / 2.0)
        .shrink(0.0)
        .radius(DIAL / 2.0)
        .fill(editor.view.look.sky())
        .border(1.0, colors.separator)
        .role(Role::Slider)
        .amount(angle, 0.0..=360.0)
        .focusable()
        .cursor(Cursor::Grab)
        .when_focus_visible(|s| s.border(2.0, colors.accent))
        .on_press_with(move |click| press(towards(click.bounds, click.position)))
        .on_drag(move |drag| turn(towards(drag.bounds, drag.position)))
        .on_key(Key::ArrowRight, step(KEY_STEP))
        .on_key(Key::ArrowDown, step(KEY_STEP))
        .on_key(Key::ArrowLeft, step(-KEY_STEP))
        .on_key(Key::ArrowUp, step(-KEY_STEP))
        .child(sun.absolute().inset(0.0).ignore_pointer().decorative())
}

/// The direction of a point seen from the middle, in degrees clockwise from the top.
fn towards(dial: Rect, point: Point) -> f32 {
    let [x, y] = dial.center();
    let angle = (point.x - x).atan2(y - point.y).to_degrees();
    ((angle / NOTCH).round() * NOTCH).rem_euclid(360.0)
}
