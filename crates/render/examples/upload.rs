//! What it costs to bring the picture of a page to the graphics card, by size and by part that
//! changed. Nothing is checked: run it before and after a change.
//!
//! ```sh
//! cargo run -p solstice-render --example upload --release
//! ```

#![allow(
    clippy::expect_used,
    clippy::print_stdout,
    reason = "a tool for developers"
)]

use solstice_render::{AdapterChoice, NoGlyphs, Offscreen, PixelRect, Pixels, Target};
use solstice_ui::scene::{Command, Corners, Picture, Rect, Scene, TextureId};
use std::time::Instant;

const PAGE: TextureId = TextureId::Page(1);
const FRAMES: usize = 60;
const SCREENS: [(&str, [u32; 2]); 2] = [("full HD", [1920, 1080]), ("4K", [3840, 2160])];

fn main() {
    let screen = Offscreen::new(AdapterChoice::Hardware);
    let mut screen = screen
        .or_else(|_| Offscreen::new(AdapterChoice::Software))
        .expect("a graphics adapter");
    println!("on {}", screen.gpu().description());
    println!("for each picture, in milliseconds: until our thread is free, and until it is drawn");
    println!(
        "{:<10}{:<28}{:>8}{:>8}{:>8}{:>10}{:>8}",
        "page", "what changed", "MiB", "best", "usual", "best", "usual"
    );
    for (name, size) in SCREENS {
        let [width, height] = size;
        let parts = [
            ("everything: it scrolls", vec![whole(size)]),
            (
                "a quarter: a video",
                vec![part(0, 0, width / 2, height / 2)],
            ),
            ("a line of text", vec![part(200, 300, 640, 24)]),
            ("a caret", vec![part(200, 300, 2, 24)]),
        ];
        for (what, damage) in parts {
            measure(&mut screen, name, what, size, &damage);
        }
    }
}

/// The page alone, in the whole window.
fn scene_of([width, height]: [u32; 2]) -> Scene {
    let page = Picture {
        texture: PAGE,
        rect: Rect::new(0.0, 0.0, width as f32, height as f32),
        source: Rect::new(0.0, 0.0, 1.0, 1.0),
        corners: Corners::all(10.0),
        opacity: 1.0,
    };
    Scene {
        commands: vec![Command::Picture(page)],
        ..Scene::default()
    }
}

fn window(screen: &Offscreen, [width, height]: [u32; 2]) -> wgpu::TextureView {
    let texture = screen
        .gpu()
        .device()
        .create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            // The format the offscreen renderer draws in.
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

/// On a busy machine, only the best time says something.
fn best_and_usual(mut times: Vec<f64>) -> (f64, f64) {
    times.sort_unstable_by(f64::total_cmp);
    let usual = times.get(times.len() / 2).copied().unwrap_or_default();
    (times.first().copied().unwrap_or_default(), usual)
}

fn whole([width, height]: [u32; 2]) -> PixelRect {
    part(0, 0, width, height)
}

fn part(x: u32, y: u32, width: u32, height: u32) -> PixelRect {
    PixelRect {
        x,
        y,
        width,
        height,
    }
}

fn measure(screen: &mut Offscreen, page: &str, what: &str, size: [u32; 2], damage: &[PixelRect]) {
    let [width, height] = size;
    let pixels = vec![200; width as usize * height as usize * 4];
    let scene = scene_of(size);
    let window = window(screen, size);
    let (mut ours, mut drawn) = (Vec::new(), Vec::new());
    for _ in 0..FRAMES {
        let start = Instant::now();
        let picture = Pixels::from_page(&pixels, width, height);
        let pictures = screen.renderer().pictures();
        pictures.update(PAGE, &picture, damage).expect("a page");
        ours.push(start.elapsed().as_secs_f64() * 1_000.0);
        let target = Target {
            view: &window,
            size,
            scale: 1.0,
        };
        let renderer = screen.renderer();
        renderer
            .render(&scene, &target, &mut NoGlyphs)
            .expect("a frame");
        let device = screen.gpu().device();
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("a frame");
        drawn.push(start.elapsed().as_secs_f64() * 1_000.0);
    }
    let bytes: u32 = damage.iter().map(|area| area.width * area.height * 4).sum();
    let mib = f64::from(bytes) / f64::from(1 << 20);
    let (best, usual) = best_and_usual(ours);
    print!("{page:<10}{what:<28}{mib:>8.2}{best:>8.2}{usual:>8.2}");
    let (best, usual) = best_and_usual(drawn);
    println!("{best:>10.2}{usual:>8.2}");
}
