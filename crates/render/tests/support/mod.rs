//! A drawing room for tests: software adapter, fonts of the repository, short scene builders.
#![allow(
    dead_code,
    unreachable_pub,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::unnecessary_wraps,
    reason = "shared by test binaries that each use a part of it"
)]

use cosmic_text::{
    Attrs, Buffer, Family, FontSystem, Metrics, Shaping, SwashCache, Weight, fontdb,
};
use image::RgbaImage;
use solstice_render::{AdapterChoice, FontGlyphs, GlyphSource, Offscreen};
use solstice_ui::scene::{
    Border, Color, Command, Corners, Fill, Glyph, GlyphRun, GradientStop, Icon, Quad, Rect, Scene,
    Shadow,
};
use std::path::Path;

pub const INK: u32 = 0x16_172b;
pub const FROST: u32 = 0xf4_f5fa;
pub const EMBER: u32 = 0xff_8a5c;
pub const DAWN: u32 = 0xff_c27a;
pub const DUSK: u32 = 0x6c_5ce0;
pub const TIDE: u32 = 0x2f_9e8f;

pub struct Studio {
    pub offscreen: Offscreen,
    pub fonts: FontSystem,
    pub scaler: SwashCache,
}

impl Studio {
    /// References are made on the software rasteriser: it is picked by name, not by luck. Without
    /// it the tests still run, and say why they may disagree with the references.
    pub fn new() -> Self {
        let offscreen = Offscreen::new(AdapterChoice::Software).unwrap_or_else(|error| {
            println!("{error}: falling back to the default adapter, references may not match");
            Offscreen::new(AdapterChoice::Hardware).expect("a graphics adapter")
        });
        println!("drawing on {}", offscreen.gpu().description());
        Self {
            offscreen,
            fonts: repository_fonts(),
            scaler: SwashCache::new(),
        }
    }

    /// The fonts that shaped the lines of this studio.
    pub fn glyphs(&mut self) -> FontGlyphs<'_> {
        FontGlyphs {
            fonts: &mut self.fonts,
            scaler: &mut self.scaler,
        }
    }

    pub fn draw(&mut self, scene: &Scene, size: [u32; 2], scale: f32) -> RgbaImage {
        let mut glyphs = FontGlyphs {
            fonts: &mut self.fonts,
            scaler: &mut self.scaler,
        };
        draw_with(&mut self.offscreen, scene, size, scale, &mut glyphs)
    }

    /// Shapes a line whose top left corner is at a logical position.
    pub fn line(&mut self, text: &str, at: [f32; 2], style: Style, scale: f32) -> Command {
        let size = style.size * scale;
        let mut buffer = Buffer::new(&mut self.fonts, Metrics::new(size, size * 1.4));
        let attrs = Attrs::new()
            .family(Family::Name("Geist"))
            .weight(Weight(style.weight));
        buffer.set_text(text, &attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut self.fonts, false);
        let origin = (at[0] * scale, at[1] * scale);
        let glyphs: Vec<Glyph> = buffer
            .layout_runs()
            .flat_map(|run| {
                let baseline = (origin.0, origin.1 + run.line_y.round());
                run.glyphs
                    .iter()
                    .map(move |glyph| glyph.physical(baseline, 1.0))
            })
            .map(|physical| Glyph {
                key: physical.cache_key,
                x: physical.x,
                y: physical.y,
            })
            .collect();
        Command::Text(GlyphRun {
            glyphs: glyphs.into(),
            color: style.color,
        })
    }
}

pub fn draw_with(
    offscreen: &mut Offscreen,
    scene: &Scene,
    [width, height]: [u32; 2],
    scale: f32,
    glyphs: &mut dyn GlyphSource,
) -> RgbaImage {
    let image = offscreen
        .draw(scene, [width, height], scale, glyphs)
        .expect("a frame");
    RgbaImage::from_raw(width, height, image.data).expect("a whole image")
}

#[derive(Clone, Copy)]
pub struct Style {
    pub size: f32,
    pub weight: u16,
    pub color: Color,
}

impl Style {
    pub fn body(color: Color) -> Self {
        Self {
            size: 13.0,
            weight: 400,
            color,
        }
    }
}

fn repository_fonts() -> FontSystem {
    let fonts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts");
    let mut database = fontdb::Database::new();
    database.load_fonts_dir(fonts);
    FontSystem::new_with_locale_and_db("en".into(), database)
}

pub fn scene(commands: Vec<Command>) -> Scene {
    Scene { commands }
}

/// A plain rectangle, to be completed with struct update syntax.
pub fn block(rect: Rect, fill: impl Into<Fill>) -> Quad {
    Quad {
        rect,
        corners: Corners::default(),
        fill: fill.into(),
        border: None,
        shadow: None,
    }
}

pub fn ground(color: Color) -> Command {
    Command::Quad(block(Rect::new(0.0, 0.0, 4000.0, 4000.0), color))
}

pub fn linear(angle: f32, colors: &[Color]) -> Fill {
    let last = (colors.len() - 1).max(1) as f32;
    Fill::Linear {
        angle,
        stops: (0_u8..)
            .zip(colors)
            .map(|(index, &color)| GradientStop {
                offset: f32::from(index) / last,
                color,
            })
            .collect(),
    }
}

pub fn border(width: f32, color: Color) -> Option<Border> {
    Some(Border { width, color })
}

pub fn shadow(blur: f32, drop: f32, color: Color) -> Option<Shadow> {
    Some(Shadow {
        color,
        blur,
        spread: 0.0,
        offset: [0.0, drop],
    })
}

pub fn icon(name: &'static str, rect: Rect, color: Color) -> Command {
    Command::Icon(Icon { name, rect, color })
}
