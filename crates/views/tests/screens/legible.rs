//! Whatever the sky, what is written can be read and what is drawn can be seen, once every layer
//! above and below is taken into account.

#![allow(clippy::unwrap_used, reason = "a helper that fails fails its test")]

use crate::library::visit;
use crate::overlays::toasts::three_messages;
use crate::sidebar::scenes::{busy, empty, lived_in, worlds};
use crate::stage::situations::{on_page, reading};
use crate::support::{Screen, screen};
use proptest::prelude::*;
use solstice_application::features::command_bar::CommandBarCommand;
use solstice_application::features::permissions::SiteCommand;
use solstice_application::features::spaces::SpaceCommand;
use solstice_application::features::switcher::SwitcherCommand;
use solstice_domain::ids::RuleId;
use solstice_domain::omnibox::CommandBarMode;
use solstice_domain::page::PageError;
use solstice_domain::routing::{MatchKind, RouteTarget, RoutingRule};
use solstice_domain::theme::{Appearance, Rgb, SpaceTheme};
use solstice_domain::workspace::SpaceUpdate;
use solstice_testkit::browser::Browser;
use solstice_ui::scene::{Color, Command as Paint, Fill, Layer, Rect, Scene};
use solstice_views::Look;

/// What the scene shows at one point, with or without what is written there.
struct Eye<'a> {
    scene: &'a Scene,
    /// The only text or pictogram that is not ignored.
    mark: Option<usize>,
}

/// A group being painted: its colour so far, multiplied by its opacity, and where the point is in
/// there.
struct Group {
    color: [f32; 4],
    layer: Layer,
    point: Option<[f32; 2]>,
}

fn over(below: &mut [f32; 4], color: Color) {
    let Color { r, g, b, a } = color;
    for (below, part) in below.iter_mut().zip([r * a, g * a, b * a, a]) {
        *below = part + *below * (1.0 - a);
    }
}

fn holds(rect: Rect, [x, y]: [f32; 2]) -> bool {
    x >= rect.x && x < rect.right() && y >= rect.y && y < rect.bottom()
}

fn color_at(fill: &Fill, rect: Rect, [x, y]: [f32; 2]) -> Color {
    let (angle, stops) = match fill {
        Fill::Solid(color) => return *color,
        Fill::Linear { angle, stops } => (*angle, stops),
    };
    // As in CSS: the gradient goes from corner to corner, whatever its angle.
    let (sin, cos) = angle.to_radians().sin_cos();
    let length = (rect.width * sin).abs() + (rect.height * cos).abs();
    let [middle_x, middle_y] = rect.center();
    let along = (x - middle_x) * sin - (y - middle_y) * cos;
    let at = (along / length.max(1.0) + 0.5).clamp(0.0, 1.0);
    let after = stops.iter().position(|stop| stop.offset >= at);
    let after = after.unwrap_or(stops.len() - 1);
    let (from, to) = (stops[after.saturating_sub(1)], stops[after]);
    let share = (at - from.offset) / (to.offset - from.offset).max(1e-6);
    let between = bytes(from.color).mix(bytes(to.color), share);
    let alpha = from.color.mix(to.color, share).a;
    Color::from_bytes(between.r, between.g, between.b).alpha(alpha)
}

fn bytes(color: Color) -> Rgb {
    let [red, green, blue] = [color.r, color.g, color.b].map(|part| (part * 255.0).round() as u8);
    Rgb::new(red, green, blue)
}

impl Eye<'_> {
    fn sees(&self, point: [f32; 2]) -> Rgb {
        let ground = Group {
            color: [0.0, 0.0, 0.0, 1.0],
            layer: Layer::default(),
            point: Some(point),
        };
        let mut groups = vec![ground];
        for (index, paint) in self.scene.commands.iter().enumerate() {
            let group = groups.last_mut().unwrap();
            let point = group.point;
            match paint {
                Paint::Push(layer) => {
                    let inside = point.filter(|point| {
                        let clip = layer.clip;
                        clip.is_none_or(|(clip, _)| holds(clip, *point))
                    });
                    let point = inside.map(|point| {
                        let local = |i: usize| {
                            let origin = layer.origin[i];
                            (point[i] - layer.offset[i] - origin) / layer.scale + origin
                        };
                        [local(0), local(1)]
                    });
                    groups.push(Group {
                        color: [0.0; 4],
                        layer: *layer,
                        point,
                    });
                }
                Paint::Pop => {
                    let Group { color, layer, .. } = groups.pop().unwrap();
                    let below = &mut groups.last_mut().unwrap().color;
                    let shown = color.map(|part| part * layer.opacity);
                    for (below, part) in below.iter_mut().zip(shown) {
                        *below = part + *below * (1.0 - shown[3]);
                    }
                }
                Paint::Quad(quad) => {
                    if let Some(point) = point.filter(|point| holds(quad.rect, *point)) {
                        over(&mut group.color, color_at(&quad.fill, quad.rect, point));
                    }
                }
                Paint::Text(run) if self.mark == Some(index) => over(&mut group.color, run.color),
                Paint::Icon(icon) if self.mark == Some(index) => over(&mut group.color, icon.color),
                _ => {}
            }
        }
        let [r, g, b, a] = groups[0].color;
        bytes(Color { r, g, b, a })
    }
}

/// A text or a pictogram, and how much it stands out from what is around.
#[derive(Debug)]
pub(crate) struct Mark {
    pub is_text: bool,
    pub color: Color,
    #[expect(dead_code, reason = "shown when a test fails")]
    pub at: [f32; 2],
    pub contrast: f32,
}

fn marks(scene: &Scene) -> Vec<Mark> {
    let mut found = Vec::new();
    let mut moves: Vec<Layer> = Vec::new();
    for (index, paint) in scene.commands.iter().enumerate() {
        let (is_text, color, local) = match paint {
            Paint::Push(layer) => {
                moves.push(*layer);
                continue;
            }
            Paint::Pop => {
                moves.pop();
                continue;
            }
            Paint::Text(run) => {
                let Some(first) = run.glyphs.first() else {
                    continue;
                };
                // A letter alone stands for the picture of a site.
                let is_text = run.glyphs.len() > 1;
                (
                    is_text,
                    run.color,
                    [first.x as f32 + 3.0, first.y as f32 - 4.0],
                )
            }
            Paint::Icon(icon) => (false, icon.color, icon.rect.center()),
            _ => continue,
        };
        let at = moves.iter().rev().fold(local, |point, layer| {
            let moved = |i: usize| {
                (point[i] - layer.origin[i]) * layer.scale + layer.origin[i] + layer.offset[i]
            };
            [moved(0), moved(1)]
        });
        let with = Eye {
            scene,
            mark: Some(index),
        };
        let without = Eye { scene, mark: None };
        let (written, ground) = (with.sees(at), without.sees(at));
        // Out of sight, or still on its way.
        if written != ground {
            found.push(Mark {
                is_text,
                color,
                at,
                contrast: written.contrast(ground),
            });
        }
    }
    found
}

/// What does not stand out as much as it should: 4.5 for words, 3 for pictograms and for what is
/// turned off.
pub(crate) fn faults(screen: &Screen) -> Vec<Mark> {
    let state = screen.state();
    let look = Look::new(state.state().palette(state.window()));
    let off = look.tokens.colors.text_disabled;
    let marks = marks(screen.scene());
    assert!(marks.len() > 10, "too little is seen: {marks:?}");
    let weak = |mark: &Mark| {
        let least = if mark.is_text && mark.color != off {
            4.5
        } else {
            3.0
        };
        // The colours of the scene are not whole bytes.
        mark.contrast < least - 0.05
    };
    marks.into_iter().filter(weak).collect()
}

/// The window at rest, under this sky.
pub(crate) fn seen(browser: Browser, sky: SpaceTheme) -> Screen {
    let mut screen = screen(under(browser, sky));
    screen.ui().set_reduced_motion(true);
    screen.advance(300.0);
    screen
}

pub(crate) fn any_sky() -> impl Strategy<Value = SpaceTheme> {
    let color = any::<(u8, u8, u8)>().prop_map(|(r, g, b)| Rgb::new(r, g, b));
    let colors = prop::collection::vec(color, 1..=3);
    let appearance = prop::sample::select(vec![Appearance::Light, Appearance::Dark]);
    (colors, 0.0_f32..360.0, 0.0_f32..=1.0, appearance).prop_map(
        |(colors, angle, intensity, appearance)| SpaceTheme {
            colors,
            angle,
            intensity,
            grain: 0.0,
            appearance,
        },
    )
}

fn under(mut browser: Browser, sky: SpaceTheme) -> Browser {
    let space = browser.window().space;
    browser.arrange(|state| {
        state.settings.reduce_motion = true;
        let update = SpaceUpdate {
            theme: Some(sky),
            ..SpaceUpdate::default()
        };
        state.workspace.update_space(space, update).unwrap();
    });
    browser
}

/// What a screen shows, and how to get there.
type Setting = (&'static str, fn() -> Browser);

/// Every kind of screen, most of them with a furnished sidebar beside.
pub(crate) const SCENES: [Setting; 14] = [
    ("a sidebar", || lived_in("first-light")),
    ("a sidebar with much going on", || busy("first-light")),
    ("a new space", || empty("first-light")),
    ("many spaces", || worlds(14)),
    ("the command bar", || {
        with(|browser| browser.send(CommandBarCommand::Open(CommandBarMode::NewTab)))
    }),
    ("the panel of the site", || {
        let (mut browser, _) = reading();
        browser.send(SiteCommand::TogglePanel);
        browser
    }),
    ("the editor of a space", || {
        with(|browser| browser.send(SpaceCommand::StartEditing(browser.window().space)))
    }),
    ("the switcher", || {
        with(|browser| browser.send(SwitcherCommand::Next))
    }),
    ("messages", three_messages),
    ("a page that cannot be opened", || {
        let (mut browser, tab) = reading();
        on_page(&mut browser, tab, |page| {
            page.error = Some(PageError {
                url: "https://nowhere.example".into(),
                code: -105,
                name: "ERR_NAME_NOT_RESOLVED".into(),
            });
        });
        browser
    }),
    ("the history", || at("solstice://library/history")),
    ("the settings of privacy", || {
        at("solstice://settings/privacy")
    }),
    ("the settings of spaces", || {
        at("solstice://settings/spaces")
    }),
    ("the rules of links", || {
        let mut browser = at("solstice://settings/links");
        browser.arrange(|state| {
            state.rules.push(RoutingRule {
                id: RuleId(1),
                kind: MatchKind::Host,
                pattern: "example.com".into(),
                target: RouteTarget::MiniWindow,
                enabled: true,
            });
        });
        browser
    }),
];

fn with(change: impl FnOnce(&mut Browser)) -> Browser {
    let mut browser = lived_in("first-light");
    change(&mut browser);
    browser
}

fn at(address: &str) -> Browser {
    with(|browser| visit(browser, address))
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 40,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn every_screen_is_legible_under_any_sky(
        (name, scene) in prop::sample::select(SCENES.to_vec()),
        sky in any_sky(),
    ) {
        let faults = faults(&seen(scene(), sky));
        prop_assert!(faults.is_empty(), "{name}: {faults:?}");
    }
}
