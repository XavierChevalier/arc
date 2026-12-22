//! What differs between two pictures, and whether anybody would see it.

use super::Tolerance;
use image::RgbaImage;

/// Side of the square in which pixels are close to one another: about that of a small icon.
const CLOSE: u32 = 16;

pub(super) struct Comparison {
    /// How many pixels look different.
    pub(super) different: u32,
    pub(super) crowd: Crowd,
    /// The reference in pale gray, with what changed in red.
    pub(super) picture: RgbaImage,
}

impl Comparison {
    pub(super) fn between(expected: &RgbaImage, actual: &RgbaImage, threshold: f32) -> Self {
        let mut different = Vec::new();
        let mut picture = expected.clone();
        for ((x, y, pixel), other) in picture.enumerate_pixels_mut().zip(actual.pixels()) {
            if distance(pixel.0, other.0) > threshold {
                different.push((x, y));
                pixel.0 = [220, 30, 50, 255];
            } else {
                let [r, g, b, a] = pixel.0.map(u32::from);
                let gray = (r * 3 + g * 6 + b) / 10 * a / 255 + (255 - a);
                pixel.0 = [200 + (gray * 45 / 255) as u8; 4];
                pixel.0[3] = u8::MAX;
            }
        }
        Self {
            different: different.len() as u32,
            crowd: Crowd::among(&different, expected.width()),
            picture,
        }
    }

    pub(super) fn ratio(&self) -> f32 {
        let pixels = (self.picture.width() * self.picture.height()).max(1);
        self.different as f32 / pixels as f32
    }

    pub(super) fn is_within(&self, tolerance: Tolerance) -> bool {
        self.ratio() <= tolerance.ratio && self.crowd.size <= tolerance.together
    }
}

/// The square of a picture where the most pixels differ.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Crowd {
    size: u32,
    /// The middle of the square.
    pub(super) around: (u32, u32),
}

impl Crowd {
    /// Slides the square over the picture, wherever it may stand. `spots` go from top to bottom.
    fn among(spots: &[(u32, u32)], width: u32) -> Self {
        let mut crowd = Self::default();
        let mut columns = vec![0_u32; width as usize];
        let mut leaving = spots.iter().peekable();
        for row in spots.chunk_by(|(_, y), (_, next)| y == next) {
            let bottom = row[0].1;
            for (x, _) in row {
                columns[*x as usize] += 1;
            }
            while let Some((x, _)) = leaving.next_if(|(_, y)| y + CLOSE <= bottom) {
                columns[*x as usize] -= 1;
            }
            let mut size = 0;
            for right in 0..width {
                size += columns[right as usize];
                if let Some(left) = right.checked_sub(CLOSE) {
                    size -= columns[left as usize];
                }
                if size > crowd.size {
                    let middle = |end: u32| end.saturating_sub(CLOSE / 2);
                    crowd = Self {
                        size,
                        around: (middle(right), middle(bottom)),
                    };
                }
            }
        }
        crowd
    }
}

/// Distance between two straight RGBA colours in `OKLab`, on whichever of black and white shows
/// them the most different: alpha alone is not something one sees.
fn distance(left: [u8; 4], right: [u8; 4]) -> f32 {
    if left == right {
        return 0.0;
    }
    let on = |ground: f32| {
        let (left, right) = (oklab(over(left, ground)), oklab(over(right, ground)));
        let squares = [0, 1, 2].map(|axis| (left[axis] - right[axis]).powi(2));
        squares.iter().sum::<f32>().sqrt()
    };
    on(0.0).max(on(1.0))
}

fn over([red, green, blue, alpha]: [u8; 4], ground: f32) -> [f32; 3] {
    let alpha = f32::from(alpha) / 255.0;
    [red, green, blue].map(|channel| f32::from(channel) / 255.0 * alpha + ground * (1.0 - alpha))
}

fn oklab(encoded: [f32; 3]) -> [f32; 3] {
    let light = encoded.map(|channel| {
        if channel <= 0.04045 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    });
    let cones = [
        mix([0.412_221_46, 0.536_332_55, 0.051_445_995], light).cbrt(),
        mix([0.211_903_5, 0.680_699_5, 0.107_396_96], light).cbrt(),
        mix([0.088_302_46, 0.281_718_85, 0.629_978_7], light).cbrt(),
    ];
    [
        mix([0.210_454_26, 0.793_617_8, -0.004_072_047], cones),
        mix([1.977_998_5, -2.428_592_2, 0.450_593_7], cones),
        mix([0.025_904_037, 0.782_771_77, -0.808_675_77], cones),
    ]
}

fn mix(shares: [f32; 3], of: [f32; 3]) -> f32 {
    shares
        .iter()
        .zip(of)
        .map(|(share, part)| share * part)
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hidden_colour_of_transparent_pixels_does_not_count() {
        assert!(distance([255, 0, 0, 0], [0, 0, 255, 0]) < 1e-6);
        assert!(distance([255, 0, 0, 0], [255, 0, 0, 255]) > 0.2);
    }
}
