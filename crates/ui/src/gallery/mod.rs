//! Small views that show every control in its states, for golden images.
//!
//! A [`Story`] is a view of a known size and what a person does to it before the picture is taken.
//! [`Story::show`] plays it without a window and gives the scene to draw: the same one every time.
//!
//! ```
//! use solstice_ui::{Fonts, gallery};
//!
//! let fonts = Fonts::embedded();
//! for story in gallery::stories() {
//!     for theme in gallery::themes() {
//!         let scene = story.show(&theme, &fonts, 2.0);
//!         assert!(!scene.commands.is_empty(), "{}-{}", story.name(), theme.name);
//!     }
//! }
//! ```

mod controls;
mod lists;
mod overlays;
mod themes;

pub use themes::{Theme, dark, light, themes};

use crate::controls::{Tokens, tooltip};
use crate::element::{Element, column};
use crate::geometry::Size;
use crate::scene::{Scene, Shadow};
use crate::style::{Align, LayoutStyle, PaintStyle, TextStyle};
use crate::testing::Harness;
use crate::text::Fonts;
use crate::ui::Lift;
use std::fmt;

/// The screen of a story. Its messages mean nothing.
pub type Stage = Harness<(), ()>;

type Pose = Box<dyn Fn(&mut Stage)>;

/// One picture of the gallery.
pub struct Story {
    name: &'static str,
    size: Size,
    view: fn(&Tokens) -> Element<()>,
    pose: Pose,
    /// Something in it never stops.
    moving: bool,
}

impl Story {
    fn new(name: &'static str, width: f32, height: f32, view: fn(&Tokens) -> Element<()>) -> Self {
        Self {
            name,
            size: Size::new(width, height),
            view,
            pose: Box::new(|_| {}),
            moving: false,
        }
    }

    fn posed(mut self, pose: impl Fn(&mut Stage) + 'static) -> Self {
        self.pose = Box::new(pose);
        self
    }

    fn moving(mut self) -> Self {
        self.moving = true;
        self
    }

    /// Fit for a file name, and unique.
    pub fn name(&self) -> &'static str {
        self.name
    }

    /// In logical pixels.
    pub fn size(&self) -> Size {
        self.size
    }

    /// Shows the story and plays it to its end. The renderer must draw with the same `fonts`.
    pub fn stage(&self, theme: &Theme, fonts: &Fonts, scale: f32) -> Stage {
        let (tokens, backdrop, view) = (theme.tokens, theme.backdrop, self.view);
        let page = move |(): &()| {
            column()
                .align(Align::Start)
                .padding(16.0)
                .gap(12.0)
                .fill(backdrop)
                .font(tokens.fonts.body.size, tokens.fonts.body.line_height)
                .color(tokens.colors.text)
                .child(view(&tokens))
        };
        let mut stage = Harness::with_fonts(fonts.clone(), (), page)
            .size(self.size.width, self.size.height)
            .scale(scale);
        stage.ui().set_tooltip_view(tooltip(&tokens));
        let shadow = Shadow {
            color: tokens.colors.shadow,
            blur: 20.0,
            spread: 0.0,
            offset: [0.0, 8.0],
        };
        stage.ui().set_lift(Lift::new(tokens.colors.panel, shadow));
        (self.pose)(&mut stage);
        if !self.moving {
            stage.settle();
        }
        stage
    }

    /// The drawing commands of the picture.
    pub fn show(&self, theme: &Theme, fonts: &Fonts, scale: f32) -> Scene {
        self.stage(theme, fonts, scale).scene().clone()
    }
}

impl fmt::Debug for Story {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Story")
            .field("name", &self.name)
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

/// Every story, in a stable order.
pub fn stories() -> Vec<Story> {
    let mut stories = controls::stories();
    stories.extend(overlays::stories());
    stories.extend(lists::stories());
    stories
}
