//! Cost of a frame, targets of every kind, and loss of the device.

mod support;

use solstice_render::{
    AdapterChoice, Created, Gpu, NoGlyphs, Offscreen, Pixels, RenderError, Renderer, Target, wgpu,
};
use solstice_testkit::golden::assert_golden;
use solstice_ui::scene::{Color, Command, Corners, Layer, Picture, Quad, Rect, Scene, TextureId};
use support::*;

const SIZE: [u32; 2] = [1280, 800];

/// Tick at which the command bar of the window is fully open.
const OPEN: u16 = 15;

/// A window as the browser draws it: sky, sidebar, page, and a command bar opening over it.
fn window(studio: &mut Studio, tick: u16) -> Scene {
    let frost = Color::hex(FROST);
    let sky = linear(160.0, &[Color::hex(DUSK), Color::hex(EMBER)]);
    let whole = Rect::new(0.0, 0.0, 1280.0, 800.0);
    let corners = Corners::all(12.0);
    let mut picture = scene(vec![
        Command::Quad(block(whole, sky)),
        Command::Grain {
            rect: whole,
            corners: Corners::default(),
            amount: 0.2,
        },
    ]);
    for row in 0_u8..18 {
        let y = 60.0 + f32::from(row) * 36.0;
        let color = if row == 3 { Color::hex(INK) } else { frost };
        if row == 3 {
            picture.push(Command::Quad(Quad {
                corners: Corners::all(9.0),
                shadow: shadow(8.0, 2.0, Color::BLACK.alpha(0.2)),
                ..block(Rect::new(8.0, y, 224.0, 34.0), frost.alpha(0.9))
            }));
        }
        picture.push(icon("globe", Rect::new(18.0, y + 9.0, 16.0, 16.0), color));
        picture.push(studio.line(
            "A tab with a title",
            [44.0, y + 8.0],
            Style::body(color),
            1.0,
        ));
    }
    let page = Rect::new(248.0, 8.0, 1024.0, 784.0);
    picture.push(Command::Quad(Quad {
        corners,
        shadow: shadow(30.0, 10.0, Color::BLACK.alpha(0.3)),
        ..block(page, Color::WHITE)
    }));
    picture.push(Command::Picture(Picture {
        texture: TextureId::Page(1),
        rect: page,
        source: Rect::UNIT,
        corners,
        opacity: 1.0,
    }));
    let bar = Rect::new(400.0, 180.0, 560.0, 300.0);
    let left = f32::from(OPEN - tick);
    let opening = Layer {
        opacity: 1.0 - left * 0.04,
        scale: 1.0 - left * 0.003,
        origin: bar.center(),
        ..Layer::default()
    };
    let hint = studio.line(
        "Search or type an address",
        [440.0, 200.0],
        Style::body(frost),
        1.0,
    );
    picture.layer(opening, |panel| {
        panel.push(Command::Backdrop {
            rect: bar,
            corners,
            radius: 40.0,
        });
        panel.push(Command::Quad(Quad {
            corners,
            border: border(1.0, Color::WHITE.alpha(0.2)),
            ..block(bar, Color::hex(INK).alpha(0.7))
        }));
        panel.push(icon("search", Rect::new(412.0, 198.0, 20.0, 20.0), frost));
        panel.push(hint);
    });
    picture
}

fn target(gpu: &Gpu, format: wgpu::TextureFormat, size: [u32; 2]) -> wgpu::TextureView {
    let texture = gpu.device().create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

fn finish(gpu: &Gpu) {
    let outcome = gpu.device().poll(wgpu::PollType::wait_indefinitely());
    assert!(outcome.is_ok(), "{outcome:?}");
}

#[test]
fn a_warm_window_creates_nothing_and_draws_in_few_calls() {
    let mut studio = Studio::new();
    let gpu = studio.offscreen.gpu().clone();
    let view = target(&gpu, wgpu::TextureFormat::Bgra8Unorm, SIZE);
    let mut renderer = Renderer::new(&gpu, wgpu::TextureFormat::Bgra8Unorm);
    let page = vec![240; 1024 * 784 * 4];
    let pixels = Pixels::from_page(&page, 1024, 784);
    let id = TextureId::Page(1);
    renderer.pictures().update(id, &pixels, &[]).unwrap();
    let mut objects = Vec::new();
    for tick in 0..12 {
        let picture = window(&mut studio, tick);
        let to = Target {
            view: &view,
            size: SIZE,
            scale: 1.0,
        };
        let stats = renderer
            .render(&picture, &to, &mut studio.glyphs())
            .unwrap();
        finish(&gpu);
        // The library's own count also sees staging memory.
        let live = gpu.device().get_internal_counters().hal;
        objects.push([live.buffers, live.textures, live.bind_groups].map(|count| count.read()));
        if tick >= 3 {
            assert_eq!(stats.created, Created::default(), "at frame {tick}");
            assert!(stats.draws <= 16, "{} draws", stats.draws);
            assert!(stats.passes <= 14, "{} passes", stats.passes);
        }
    }
    assert!(objects[3..].iter().all(|count| *count == objects[3]));
}

#[test]
fn a_whole_window_looks_like_one() {
    let mut studio = Studio::new();
    let page: Vec<u8> = [250, 250, 252, 255].repeat(1024 * 784);
    let pixels = Pixels::from_page(&page, 1024, 784);
    let pictures = studio.offscreen.renderer().pictures();
    pictures.update(TextureId::Page(1), &pixels, &[]).unwrap();
    let picture = window(&mut studio, OPEN);
    assert_golden("window", &studio.draw(&picture, SIZE, 1.0));
}

#[test]
fn a_scene_without_glass_is_painted_straight_to_the_window() {
    let mut studio = Studio::new();
    let gpu = studio.offscreen.gpu().clone();
    let view = target(&gpu, wgpu::TextureFormat::Bgra8Unorm, [64, 64]);
    let mut renderer = Renderer::new(&gpu, wgpu::TextureFormat::Bgra8Unorm);
    let to = Target {
        view: &view,
        size: [64, 64],
        scale: 1.0,
    };
    let picture = scene(vec![
        ground(Color::WHITE),
        icon("plus", Rect::new(4.0, 4.0, 20.0, 20.0), Color::BLACK),
    ]);
    let stats = renderer
        .render(&picture, &to, &mut studio.glyphs())
        .unwrap();
    assert_eq!((stats.passes, stats.draws, stats.instances), (1, 1, 2));
}

#[test]
fn every_kind_of_window_format_is_accepted() {
    let mut studio = Studio::new();
    let gpu = studio.offscreen.gpu().clone();
    for format in [
        wgpu::TextureFormat::Bgra8Unorm,
        wgpu::TextureFormat::Bgra8UnormSrgb,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        wgpu::TextureFormat::Rgba16Float,
        wgpu::TextureFormat::Rgb10a2Unorm,
    ] {
        let view = target(&gpu, format, [320, 200]);
        let mut renderer = Renderer::new(&gpu, format);
        let to = Target {
            view: &view,
            size: [320, 200],
            scale: 1.0,
        };
        let picture = window(&mut studio, 1);
        let outcome = renderer.render(&picture, &to, &mut studio.glyphs());
        assert!(outcome.is_ok(), "{format:?}: {outcome:?}");
    }
}

#[test]
fn a_target_that_stores_light_shows_the_same_colours() {
    const SMALL: [u32; 2] = [640, 400];
    let mut studio = Studio::new();
    let gpu = studio.offscreen.gpu().clone();
    // The same bytes seen two ways: written as light, read back as they are.
    let texture = gpu.device().create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: SMALL[0],
            height: SMALL[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[wgpu::TextureFormat::Rgba8UnormSrgb],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor {
        format: Some(wgpu::TextureFormat::Rgba8UnormSrgb),
        ..wgpu::TextureViewDescriptor::default()
    });
    let picture = window(&mut studio, OPEN);
    let expected = studio.draw(&picture, SMALL, 1.0);
    let to = Target {
        view: &view,
        size: SMALL,
        scale: 1.0,
    };
    let mut renderer = Renderer::new(&gpu, wgpu::TextureFormat::Rgba8UnormSrgb);
    renderer
        .render(&picture, &to, &mut studio.glyphs())
        .unwrap();
    let id = TextureId::Image(1);
    studio.offscreen.renderer().pictures().adopt(id, texture);
    let shown = scene(vec![Command::Picture(Picture {
        texture: id,
        rect: Rect::new(0.0, 0.0, 640.0, 400.0),
        source: Rect::UNIT,
        corners: Corners::default(),
        opacity: 1.0,
    })]);
    let actual = studio.draw(&shown, SMALL, 1.0);
    for (left, right) in expected.pixels().zip(actual.pixels()) {
        for (left, right) in left.0.iter().zip(right.0) {
            assert!(left.abs_diff(right) <= 1, "{left} became {right}");
        }
    }
}

#[test]
fn an_empty_scene_wipes_the_target() {
    let mut studio = Studio::new();
    let image = studio.draw(&Scene::default(), [4, 4], 1.0);
    assert!(image.pixels().all(|pixel| pixel.0 == [0; 4]));
}

#[test]
fn a_window_without_surface_is_skipped() {
    let mut studio = Studio::new();
    let gpu = studio.offscreen.gpu().clone();
    let view = target(&gpu, wgpu::TextureFormat::Rgba8Unorm, [4, 4]);
    let to = Target {
        view: &view,
        size: [0, 4],
        scale: 1.0,
    };
    let renderer = studio.offscreen.renderer();
    let stats = renderer.render(&scene(vec![ground(Color::WHITE)]), &to, &mut NoGlyphs);
    assert_eq!(stats.unwrap().passes, 0);
}

#[test]
fn a_lost_device_is_reported_and_another_can_take_over() {
    let mut offscreen = Offscreen::new(AdapterChoice::Software)
        .or_else(|_| Offscreen::new(AdapterChoice::Hardware))
        .unwrap();
    let picture = scene(vec![ground(Color::WHITE)]);
    assert!(offscreen.draw(&picture, [4, 4], 1.0, &mut NoGlyphs).is_ok());
    let gpu = offscreen.gpu().clone();
    gpu.device().destroy();
    finish(&gpu);
    assert!(gpu.lost().is_some());
    let outcome = offscreen.draw(&picture, [4, 4], 1.0, &mut NoGlyphs);
    assert!(matches!(outcome, Err(RenderError::DeviceLost(_))));
    assert_eq!(
        Studio::new().draw(&picture, [1, 1], 1.0).get_pixel(0, 0).0,
        [255; 4]
    );
}
