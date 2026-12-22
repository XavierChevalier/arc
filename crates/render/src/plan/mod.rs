//! From a display list to a list of draws.
//!
//! Planning is done on the processor and knows nothing of the graphics interface: transforms are
//! resolved, invisible commands dropped, clips reduced to those that cut something, and
//! neighbouring commands merged into as few draws as painting order allows.

mod area;
mod blur;
mod clip;
mod flatten;
mod picture;
mod planner;
mod shapes;
mod sprites;
mod stroke;
#[cfg(test)]
mod tests;
mod transform;

pub(crate) use blur::level_size;

use crate::records::{ClipRecord, Instance, RegionRecord, StopRecord};
use cosmic_text::CacheKey;
use solstice_ui::scene::{Scene, TextureId};
use std::ops::Range;

/// A mask or a colour bitmap in one of the atlases.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Sprite {
    pub sheet: Sheet,
    /// First texel in the atlas.
    pub texel: [u32; 2],
    pub size: [u32; 2],
    /// From the pen, or the corner of an icon, to the top left texel.
    pub offset: [i32; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sheet {
    Mask,
    Emoji,
}

/// What planning needs to know about resources. `None` means that there is nothing to draw.
pub(crate) trait Assets {
    fn glyph(&mut self, key: CacheKey) -> Option<Sprite>;
    fn icon(&mut self, name: &'static str, size: [u32; 2]) -> Option<Sprite>;
    fn picture(&self, id: TextureId) -> Option<[u32; 2]>;
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Step {
    Draw {
        instances: Range<u32>,
        picture: Option<TextureId>,
    },
    /// What follows is drawn aside, on a transparent target.
    OpenGroup,
    /// The group is drawn as one picture on the target around it.
    CloseGroup {
        instance: u32,
    },
    Backdrop(BackdropStep),
}

/// Blurs what lies under the coming instance.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct BackdropStep {
    pub depth: u32,
    /// Open targets with something painted, from the outside in. Zero is the frame itself.
    pub sources: Vec<usize>,
    /// Records of the passes: one per source, then down and up the pyramid.
    pub regions: Range<u32>,
    pub instance: u32,
}

/// Everything needed to draw a frame. Kept from one frame to the next to reuse its memory.
#[derive(Debug, Default)]
pub(crate) struct Plan {
    pub steps: Vec<Step>,
    pub instances: Vec<Instance>,
    pub clips: Vec<ClipRecord>,
    pub stops: Vec<StopRecord>,
    pub segments: Vec<[f32; 4]>,
    pub regions: Vec<RegionRecord>,
    /// Pictures drawn much smaller than they are.
    pub reduced: Vec<TextureId>,
}

impl Plan {
    /// Replaces the plan with the one of `scene` on a target of `size` pixels.
    pub(crate) fn build(
        &mut self,
        scene: &Scene,
        size: [u32; 2],
        scale: f32,
        assets: &mut dyn Assets,
    ) {
        self.clear();
        planner::Planner::new(self, assets, size, scale).run(&scene.commands);
    }

    /// Whether a step reads the frame while it is being painted.
    pub(crate) fn reads_frame(&self) -> bool {
        self.steps
            .iter()
            .any(|step| matches!(step, Step::Backdrop(_)))
    }

    fn clear(&mut self) {
        self.steps.clear();
        self.instances.clear();
        self.clips.clear();
        self.stops.clear();
        self.segments.clear();
        self.regions.clear();
        self.reduced.clear();
    }
}
