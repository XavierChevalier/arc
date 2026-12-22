use super::*;
use crate::records::Kind;
use cosmic_text::{CacheKeyFlags, Weight, fontdb};
use proptest::prelude::*;
use solstice_ui::scene::{
    Color, Command, Corners, Glyph, GlyphRun, Icon, Layer, Picture, Quad, Rect, Stroke,
};

/// Every icon and glyph exists; pictures have an even identifier.
struct Shop;

impl Assets for Shop {
    fn glyph(&mut self, _: CacheKey) -> Option<Sprite> {
        Some(Sprite {
            sheet: Sheet::Mask,
            texel: [1, 1],
            size: [8, 10],
            offset: [0, -10],
        })
    }

    fn icon(&mut self, _: &'static str, size: [u32; 2]) -> Option<Sprite> {
        Some(Sprite {
            sheet: Sheet::Mask,
            texel: [1, 1],
            size,
            offset: [0, 0],
        })
    }

    fn picture(&self, id: TextureId) -> Option<[u32; 2]> {
        let (TextureId::Page(number) | TextureId::Image(number)) = id;
        number.is_multiple_of(2).then_some([64, 64])
    }
}

fn plan_at(scale: f32, commands: Vec<Command>) -> Plan {
    let mut plan = Plan::default();
    plan.build(&Scene { commands }, [200, 100], scale, &mut Shop);
    plan
}

fn plan(commands: Vec<Command>) -> Plan {
    plan_at(1.0, commands)
}

fn quad(x: f32, y: f32) -> Command {
    Command::Quad(Quad {
        rect: Rect::new(x, y, 20.0, 20.0),
        corners: Corners::all(4.0),
        fill: Color::WHITE.into(),
        border: None,
        shadow: None,
    })
}

fn icon(x: f32) -> Command {
    Command::Icon(Icon {
        name: "plus",
        rect: Rect::new(x, 0.0, 16.0, 16.0),
        color: Color::BLACK,
    })
}

fn text(x: i32) -> Command {
    let (key, _, _) = CacheKey::new(
        fontdb::ID::dummy(),
        1,
        13.0,
        (0.0, 0.0),
        Weight::NORMAL,
        CacheKeyFlags::empty(),
    );
    Command::Text(GlyphRun {
        glyphs: [Glyph { key, x, y: 20 }].into(),
        color: Color::BLACK,
    })
}

fn picture(number: u64) -> Command {
    Command::Picture(Picture {
        texture: TextureId::Image(number),
        rect: Rect::new(0.0, 0.0, 64.0, 64.0),
        source: Rect::UNIT,
        corners: Corners::default(),
        opacity: 1.0,
    })
}

fn backdrop() -> Command {
    Command::Backdrop {
        rect: Rect::new(10.0, 10.0, 80.0, 60.0),
        corners: Corners::all(8.0),
        radius: 12.0,
    }
}

fn faded(content: Vec<Command>) -> Vec<Command> {
    let layer = Layer {
        opacity: 0.5,
        ..Layer::default()
    };
    let mut commands = vec![Command::Push(layer)];
    commands.extend(content);
    commands.push(Command::Pop);
    commands
}

fn draws(plan: &Plan) -> usize {
    let is_draw = |step: &&Step| matches!(step, Step::Draw { .. });
    plan.steps.iter().filter(is_draw).count()
}

fn kinds(plan: &Plan) -> Vec<u32> {
    let kind = |instance: &Instance| instance.tags[0] & 0xff;
    plan.instances.iter().map(kind).collect()
}

#[test]
fn a_list_of_rows_is_a_single_draw() {
    let row = |index: i32| [quad(0.0, index as f32 * 20.0), icon(4.0), text(24)];
    let plan = plan((0..5).flat_map(row).collect());
    assert_eq!((plan.instances.len(), draws(&plan)), (15, 1));
}

#[test]
fn each_picture_starts_a_draw_that_shapes_can_join() {
    let plan = plan(vec![quad(0.0, 0.0), picture(2), quad(9.0, 9.0), picture(4)]);
    let expected = [
        Step::Draw {
            instances: 0..3,
            picture: Some(TextureId::Image(2)),
        },
        Step::Draw {
            instances: 3..4,
            picture: Some(TextureId::Image(4)),
        },
    ];
    assert_eq!(plan.steps, expected);
}

#[test]
fn an_unknown_picture_leaves_no_trace() {
    assert!(plan(vec![picture(3)]).steps.is_empty());
}

#[test]
fn what_is_out_of_the_window_is_dropped() {
    let far = |command| {
        let layer = Layer {
            offset: [500.0, 0.0],
            ..Layer::default()
        };
        vec![Command::Push(layer), command, Command::Pop]
    };
    assert!(plan(far(quad(0.0, 0.0))).instances.is_empty());
    assert!(plan(far(text(0))).instances.is_empty());
}

#[test]
fn an_invisible_layer_costs_nothing() {
    let mut commands = faded(vec![quad(0.0, 0.0), icon(0.0)]);
    if let Command::Push(layer) = &mut commands[0] {
        layer.opacity = 0.0;
    }
    commands.push(quad(50.0, 0.0));
    assert_eq!(plan(commands).instances.len(), 1);
}

#[test]
fn overlapping_content_fades_as_a_group() {
    let plan = plan(faded(vec![quad(0.0, 0.0), icon(2.0)]));
    let expected = [
        Step::OpenGroup,
        Step::Draw {
            instances: 0..2,
            picture: None,
        },
        Step::CloseGroup { instance: 2 },
    ];
    assert_eq!(plan.steps, expected);
    assert!((plan.instances[2].extra[0] - 0.5).abs() < f32::EPSILON);
}

#[test]
fn a_lone_shape_fades_without_a_group() {
    let plan = plan(faded(vec![quad(0.0, 0.0)]));
    assert_eq!((plan.steps.len(), draws(&plan)), (1, 1));
    assert!((plan.instances[0].extra[1] - 0.5).abs() < f32::EPSILON);
}

#[test]
fn an_empty_group_is_forgotten() {
    assert!(plan(faded(vec![picture(1), picture(3)])).steps.is_empty());
}

#[test]
fn a_backdrop_splits_the_draw_and_reads_what_is_under_it() {
    let plan = plan(vec![quad(0.0, 0.0), backdrop(), quad(0.0, 0.0)]);
    assert!(plan.reads_frame());
    let [Step::Draw { .. }, Step::Backdrop(step), Step::Draw { .. }] = plan.steps.as_slice() else {
        panic!("unexpected steps {:?}", plan.steps);
    };
    assert_eq!(step.sources, [0]);
    let passes = 1 + 2 * (step.depth - 1);
    assert_eq!(step.regions, 0..passes);
}

#[test]
fn a_backdrop_over_nothing_is_nothing() {
    assert!(plan(vec![backdrop()]).steps.is_empty());
}

#[test]
fn a_backdrop_in_a_fading_panel_still_sees_the_window() {
    let mut commands = vec![quad(0.0, 0.0)];
    commands.extend(faded(vec![backdrop(), quad(10.0, 10.0)]));
    let plan = plan(commands);
    let sources = plan.steps.iter().find_map(|step| match step {
        Step::Backdrop(step) => Some(step.sources.clone()),
        _ => None,
    });
    assert_eq!(sources, Some(vec![0]));
}

#[test]
fn a_scrolled_layer_keeps_its_clip_in_place() {
    let layer = Layer {
        clip: Some((Rect::new(0.0, 0.0, 200.0, 30.0), Corners::default())),
        offset: [0.0, -15.0],
        ..Layer::default()
    };
    let content = [quad(0.0, 0.0), quad(0.0, 40.0), quad(0.0, 60.0)];
    let mut commands = vec![Command::Push(layer)];
    commands.extend(content);
    commands.push(Command::Pop);
    let bounds: Vec<[f32; 4]> = plan(commands).instances.iter().map(|i| i.bounds).collect();
    assert_eq!(bounds, [[0.0, 0.0, 20.0, 5.0], [0.0, 25.0, 20.0, 30.0]]);
}

#[test]
fn icons_are_asked_for_at_their_physical_size_and_land_on_pixels() {
    let icon = Command::Icon(Icon {
        name: "plus",
        rect: Rect::new(3.3, 4.1, 16.0, 16.0),
        color: Color::BLACK,
    });
    let plan = plan_at(1.5, vec![icon]);
    let [x, y, width, height] = plan.instances[0].shape;
    assert!((width - 24.0).abs() < 1e-3 && (height - 24.0).abs() < 1e-3);
    assert!(x.fract() == 0.0 && y.fract() == 0.0);
}

#[test]
fn glyphs_stay_where_shaping_put_them() {
    let plan = plan_at(2.0, vec![text(31)]);
    assert_eq!(plan.instances[0].shape[..2], [31.0, 10.0]);
}

#[test]
fn a_thumbnail_asks_for_smaller_levels_once() {
    let small = Command::Picture(Picture {
        texture: TextureId::Page(2),
        rect: Rect::new(0.0, 0.0, 10.0, 10.0),
        source: Rect::UNIT,
        corners: Corners::default(),
        opacity: 1.0,
    });
    let plan = plan(vec![small.clone(), small, picture(2)]);
    assert_eq!(plan.reduced, [TextureId::Page(2)]);
}

#[test]
fn a_hairline_stroke_is_a_fainter_pixel() {
    let stroke = Command::Stroke(Stroke {
        points: [[10.0, 10.0], [40.0, 10.0]].into(),
        width: 0.5,
        color: Color::WHITE,
    });
    let instance = plan(vec![stroke]).instances[0];
    assert!((instance.extra[0] - 0.5).abs() < f32::EPSILON);
    assert!((instance.fill[3] - 0.5).abs() < f32::EPSILON);
}

#[test]
fn a_plan_is_empty_again_before_each_frame() {
    let mut plan = Plan::default();
    let scene = Scene {
        commands: vec![quad(0.0, 0.0), backdrop()],
    };
    for _ in 0..2 {
        plan.build(&scene, [200, 100], 1.0, &mut Shop);
    }
    assert_eq!(kinds(&plan), [Kind::Quad as u32, Kind::Backdrop as u32]);
}

fn command() -> impl Strategy<Value = Command> {
    let position = || -50.0_f32..250.0;
    prop_oneof![
        4 => (position(), position()).prop_map(|(x, y)| quad(x, y)),
        2 => position().prop_map(icon),
        2 => (0_u64..6).prop_map(picture),
        1 => Just(backdrop()),
        1 => Just(Command::Pop),
        2 => (0.0_f32..1.2, 0.0_f32..2.0, position()).prop_map(|(opacity, scale, x)| {
            Command::Push(Layer {
                clip: Some((Rect::new(x, 5.0, 90.0, 60.0), Corners::all(9.0))),
                opacity,
                scale,
                origin: [x, 0.0],
                offset: [1.5, 0.0],
            })
        }),
    ]
}

proptest! {
    #[test]
    fn any_list_gives_a_sound_plan(commands in prop::collection::vec(command(), 0..60)) {
        let plan = plan(commands);
        let mut next = 0;
        let mut open = 0_i32;
        for step in &plan.steps {
            match step {
                Step::Draw { instances, .. } => {
                    prop_assert!(instances.start == next && !instances.is_empty());
                    next = instances.end;
                }
                Step::OpenGroup => open += 1,
                Step::CloseGroup { instance } => {
                    open -= 1;
                    prop_assert_eq!(*instance, next);
                    next += 1;
                }
                Step::Backdrop(step) => {
                    prop_assert!(step.sources.iter().all(|level| *level <= open as usize));
                    prop_assert_eq!(step.instance, next);
                    next += 1;
                }
            }
            prop_assert!(open >= 0);
        }
        prop_assert_eq!((open, next as usize), (0, plan.instances.len()));
        for instance in &plan.instances {
            let [left, top, right, bottom] = instance.bounds;
            prop_assert!(left >= 0.0 && top >= 0.0 && right <= 200.0 && bottom <= 100.0);
            prop_assert!(left < right && top < bottom);
            let last_clip = instance.tags[1] + ((instance.tags[0] >> 8) & 0xff);
            prop_assert!(last_clip as usize <= plan.clips.len());
        }
    }
}
