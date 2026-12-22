//! How a Gaussian of any width is approximated by a pyramid of small filters.
//!
//! The picture is halved `depth` times, then enlarged as many times. Each step adds a known
//! variance, so the spread of the taps can be solved for the exact width asked for: a radius that
//! grows during an animation blurs more and more without visible steps.

use super::area::Area;
use crate::records::RegionRecord;

/// Enough for a standard deviation of 86 pixels, twice the widest glass on a dense screen.
const MAX_DEPTH: u32 = 6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Blur {
    /// Number of times the resolution is halved, at least one.
    pub depth: u32,
    pub spread: f32,
    /// How much of the blurred picture covers the sharp one. Below one only when the blur is
    /// narrower than what a single reduction gives.
    pub strength: f32,
}

/// Second moment of a bilinear tap `at` texels from the centre, when texel centres lie at `phase`
/// plus whole numbers: the tap is shared between two texels, which spreads it a little.
fn moment(at: f32, phase: f32) -> f32 {
    let share = (at - phase).rem_euclid(1.0);
    at * at + share * (1.0 - share)
}

/// Variance added by one reduction, in texels of its source. Mirrors `reduce_fragment`.
fn reduction(spread: f32) -> f32 {
    f32::midpoint(moment(0.0, 0.5), moment(spread, 0.5))
}

/// Variance added by one enlargement, in texels of its target. Mirrors `enlarge`.
fn enlargement(spread: f32) -> f32 {
    // Pixels lie a quarter of a texel on either side of the texel centres.
    let pair = |at: f32| f32::midpoint(moment(at, 0.25), moment(-at, 0.25));
    4.0 * (pair(0.5 * spread) * 4.0 + pair(spread) + pair(0.0)) / 6.0
}

/// Variance of the whole blur, in square pixels.
fn variance(depth: u32, spread: f32) -> f32 {
    let texel = |level: u32| 4.0_f32.powi(level.cast_signed());
    // The first reduction is a plain two-by-two average.
    let down: f32 = (1..depth).map(|l| texel(l) * reduction(spread)).sum();
    let up: f32 = (0..depth).map(|l| texel(l) * enlargement(spread)).sum();
    0.25 + down + up
}

/// Beyond this the taps leave holes between them. A single reduction needs a little more to meet
/// what two of them do at least.
fn widest_spread(depth: u32) -> f32 {
    if depth == 1 { 1.8 } else { 1.6 }
}

/// The spread that gives a variance, by bisection: the variance only grows with the spread.
fn spread_for(depth: u32, wanted: f32) -> f32 {
    let (mut low, mut high) = (0.0, widest_spread(depth));
    for _ in 0..16 {
        let middle = f32::midpoint(low, high);
        if variance(depth, middle) < wanted {
            low = middle;
        } else {
            high = middle;
        }
    }
    high
}

impl Blur {
    /// `sigma` in physical pixels. `None` when the blur would not be visible.
    pub(crate) fn with_sigma(sigma: f32) -> Option<Self> {
        if sigma < 0.1 {
            return None;
        }
        let wanted = sigma * sigma;
        let reaches = |depth: &u32| variance(*depth, widest_spread(*depth)) >= wanted;
        let depth = (1..MAX_DEPTH).find(reaches).unwrap_or(MAX_DEPTH);
        let narrowest = variance(1, 0.0);
        Some(Self {
            depth,
            spread: spread_for(depth, wanted),
            strength: (wanted / narrowest).min(1.0),
        })
    }

    /// How far around a pixel the blur looks.
    pub(crate) fn reach(&self) -> f32 {
        3.0 * variance(self.depth, self.spread).sqrt()
    }

    /// The passes between the first reduction and the final enlargement: down the pyramid, then
    /// up, restricted to what `region` needs.
    pub(crate) fn passes(&self, region: Area, size: [u32; 2]) -> Vec<RegionRecord> {
        let pass = |to: u32, from: u32| RegionRecord {
            bounds: region.reduced(to).0,
            limits: readable(region, from, size),
            extra: extra(level_size(size, to), self.spread, 1.0),
        };
        let down = (1..self.depth).map(|level| pass(level + 1, level));
        let up = (1..self.depth).rev().map(|level| pass(level, level + 1));
        down.chain(up).collect()
    }

    /// The first reduction, from a target at full resolution.
    pub(crate) fn gather(&self, region: Area, size: [u32; 2], opacity: f32) -> RegionRecord {
        RegionRecord {
            bounds: region.reduced(1).0,
            limits: readable(region, 0, size),
            extra: extra(level_size(size, 1), self.spread, opacity),
        }
    }
}

fn extra([width, height]: [u32; 2], spread: f32, opacity: f32) -> [f32; 4] {
    [width as f32, height as f32, spread, opacity]
}

/// Centres of the outermost texels painted for `region` at a level.
pub(crate) fn readable(region: Area, level: u32, size: [u32; 2]) -> [f32; 4] {
    let [width, height] = level_size(size, level).map(|side| side as f32);
    let painted = region
        .reduced(level)
        .intersect(Area([0.0, 0.0, width, height]));
    painted.outset(-0.5).0
}

/// Size of a level of the pyramid under a target of `size`.
pub(crate) fn level_size(size: [u32; 2], level: u32) -> [u32; 2] {
    size.map(|side| side.div_ceil(1 << level).max(1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn sigma_of(blur: &Blur) -> f32 {
        variance(blur.depth, blur.spread).sqrt()
    }

    #[test]
    fn no_blur_is_planned_for_an_invisible_width() {
        assert_eq!(Blur::with_sigma(0.0), None);
    }

    #[test]
    fn a_hair_of_blur_mostly_keeps_the_sharp_picture() {
        let blur = Blur::with_sigma(0.2).unwrap();
        assert!(blur.strength < 0.1);
    }

    #[test]
    fn a_pyramid_goes_down_then_comes_back() {
        let blur = Blur::with_sigma(12.0).unwrap();
        let passes = blur.passes(Area([0.0, 0.0, 256.0, 256.0]), [256, 256]);
        let widths: Vec<f32> = passes.iter().map(|pass| pass.extra[0]).collect();
        assert_eq!(widths, [64.0, 32.0, 16.0, 32.0, 64.0, 128.0]);
    }

    #[test]
    fn levels_of_odd_sizes_round_up() {
        assert_eq!(level_size([5, 1], 2), [2, 1]);
    }

    proptest! {
        #[test]
        fn the_width_asked_for_is_the_width_planned(sigma in 1.0_f32..86.0) {
            let blur = Blur::with_sigma(sigma).unwrap();
            prop_assert!((sigma_of(&blur) - sigma).abs() < 0.02 * sigma);
        }

        #[test]
        fn reads_stay_inside_the_level_below(
            left in 0.0_f32..200.0, width in 1.0_f32..300.0, sigma in 1.0_f32..40.0,
        ) {
            let size = [317, 211];
            let region = Area([left.floor(), 0.0, (left + width).ceil(), 211.0])
                .intersect(Area([0.0, 0.0, 317.0, 211.0]));
            let blur = Blur::with_sigma(sigma).unwrap();
            for pass in blur.passes(region, size) {
                prop_assert!(pass.limits[0] >= 0.5 && pass.limits[2] >= pass.limits[0]);
                prop_assert!(pass.limits[2] <= 317.0 / 2.0 + 0.5);
            }
        }
    }
}
