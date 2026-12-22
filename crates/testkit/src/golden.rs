//! Comparison of pictures with references kept in `tests/golden`.
//!
//! References are made on the software rasteriser so that every machine agrees. Two pictures are
//! compared as an eye would: small differences of colour do not count, nor do a few stray pixels.
//!
//! Run the tests with `UPDATE_GOLDEN=1` to accept what they draw as the new references, and look
//! at them before committing.

use image::{ImageError, RgbaImage};
use std::error::Error;
use std::fmt;
use std::path::{Path, PathBuf};

/// How much a picture may differ from its reference.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tolerance {
    /// Distance between two colours, from 0 to 1, below which they look the same.
    pub threshold: f32,
    /// Share of the pixels, from 0 to 1, that may look different.
    pub ratio: f32,
}

impl Default for Tolerance {
    fn default() -> Self {
        Self {
            threshold: 0.02,
            ratio: 0.0005,
        }
    }
}

#[derive(Debug)]
pub enum GoldenError {
    /// There is no reference yet.
    Missing {
        reference: PathBuf,
        actual: PathBuf,
    },
    Size {
        expected: (u32, u32),
        actual: (u32, u32),
    },
    Different {
        /// Share of the pixels that look different.
        ratio: f32,
        actual: PathBuf,
        difference: PathBuf,
    },
    File(ImageError),
}

impl fmt::Display for GoldenError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing { reference, actual } => write!(
                formatter,
                "{} does not exist; look at {} and accept it with UPDATE_GOLDEN=1",
                reference.display(),
                actual.display()
            ),
            Self::Size { expected, actual } => {
                write!(
                    formatter,
                    "the picture is {actual:?} pixels instead of {expected:?}"
                )
            }
            Self::Different {
                ratio,
                actual,
                difference,
            } => write!(
                formatter,
                "{:.3} % of the pixels differ; compare {} and {}",
                ratio * 100.0,
                actual.display(),
                difference.display()
            ),
            Self::File(error) => write!(formatter, "{error}"),
        }
    }
}

impl Error for GoldenError {}

impl From<ImageError> for GoldenError {
    fn from(error: ImageError) -> Self {
        Self::File(error)
    }
}

/// Where references are read, and where evidence of a failure is written.
#[derive(Clone, Debug)]
pub struct Golden {
    references: PathBuf,
    outputs: PathBuf,
    accepts: bool,
}

impl Golden {
    /// The directories of this repository, and the choice made with `UPDATE_GOLDEN`.
    pub fn in_repository() -> Self {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        Self {
            references: root.join("tests/golden"),
            outputs: root.join("tests-output"),
            accepts: std::env::var_os("UPDATE_GOLDEN").is_some_and(|value| value == "1"),
        }
    }

    /// Compares `actual` with the reference `name`, or makes it the reference when accepting.
    pub fn compare(
        &self,
        name: &str,
        actual: &RgbaImage,
        tolerance: Tolerance,
    ) -> Result<(), GoldenError> {
        let reference = self.references.join(format!("{name}.png"));
        if self.accepts {
            return self.accept(&reference, actual, tolerance);
        }
        if !reference.exists() {
            let actual = self.write_output(name, "actual", actual)?;
            return Err(GoldenError::Missing { reference, actual });
        }
        let expected = image::open(&reference)?.into_rgba8();
        if expected.dimensions() != actual.dimensions() {
            self.write_output(name, "actual", actual)?;
            return Err(GoldenError::Size {
                expected: expected.dimensions(),
                actual: actual.dimensions(),
            });
        }
        let comparison = Comparison::between(&expected, actual, tolerance.threshold);
        if comparison.ratio <= tolerance.ratio {
            return Ok(());
        }
        Err(GoldenError::Different {
            ratio: comparison.ratio,
            actual: self.write_output(name, "actual", actual)?,
            difference: self.write_output(name, "diff", &comparison.picture)?,
        })
    }

    /// Rewrites a reference, unless the current one is still close enough: accepting everything
    /// must not touch the files of unrelated tests.
    fn accept(
        &self,
        reference: &Path,
        actual: &RgbaImage,
        tolerance: Tolerance,
    ) -> Result<(), GoldenError> {
        let is_current = reference.exists()
            && image::open(reference).is_ok_and(|expected| {
                let expected = expected.into_rgba8();
                expected.dimensions() == actual.dimensions()
                    && Comparison::between(&expected, actual, tolerance.threshold / 4.0).ratio
                        <= 0.0
            });
        if !is_current {
            make_room(reference)?;
            actual.save(reference)?;
        }
        Ok(())
    }

    fn write_output(
        &self,
        name: &str,
        kind: &str,
        picture: &RgbaImage,
    ) -> Result<PathBuf, GoldenError> {
        let path = self.outputs.join(format!("{name}.{kind}.png"));
        make_room(&path)?;
        picture.save(&path)?;
        Ok(path)
    }
}

/// Names may hold a directory: `screens/page`.
fn make_room(file: &Path) -> Result<(), ImageError> {
    let directory = file.parent().unwrap_or(file);
    std::fs::create_dir_all(directory).map_err(ImageError::IoError)
}

/// Fails the test when `actual` does not look like the reference `name`.
///
/// # Panics
/// When the pictures differ, or when there is no reference yet.
#[allow(clippy::panic, reason = "an assertion fails by panicking")]
#[track_caller]
pub fn assert_golden(name: &str, actual: &RgbaImage) {
    let verdict = Golden::in_repository().compare(name, actual, Tolerance::default());
    if let Err(error) = verdict {
        panic!("{name}: {error}");
    }
}

struct Comparison {
    ratio: f32,
    /// The reference in pale gray, with what changed in red.
    picture: RgbaImage,
}

impl Comparison {
    fn between(expected: &RgbaImage, actual: &RgbaImage, threshold: f32) -> Self {
        let mut different = 0_u32;
        let mut picture = expected.clone();
        for (pixel, other) in picture.pixels_mut().zip(actual.pixels()) {
            if distance(pixel.0, other.0) > threshold {
                different += 1;
                pixel.0 = [220, 30, 50, 255];
            } else {
                let [r, g, b, a] = pixel.0.map(u32::from);
                let gray = (r * 3 + g * 6 + b) / 10 * a / 255 + (255 - a);
                pixel.0 = [200 + (gray * 45 / 255) as u8; 4];
                pixel.0[3] = u8::MAX;
            }
        }
        let pixels = (expected.width() * expected.height()).max(1);
        Self {
            ratio: different as f32 / pixels as f32,
            picture,
        }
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
    use image::Rgba;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// Directories of its own for each test.
    struct Sandbox(PathBuf);

    impl Sandbox {
        fn new() -> Self {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let unique = format!(
                "solstice-golden-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            );
            Self(std::env::temp_dir().join(unique))
        }

        fn golden(&self, accepts: bool) -> Golden {
            Golden {
                references: self.0.join("golden"),
                outputs: self.0.join("output"),
                accepts,
            }
        }
    }

    impl Drop for Sandbox {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn gray(value: u8) -> RgbaImage {
        RgbaImage::from_pixel(20, 20, Rgba([value, value, value, 255]))
    }

    fn verdict(sandbox: &Sandbox, picture: &RgbaImage) -> Result<(), GoldenError> {
        sandbox
            .golden(false)
            .compare("sample", picture, Tolerance::default())
    }

    fn accept(sandbox: &Sandbox, picture: &RgbaImage) {
        sandbox
            .golden(true)
            .compare("sample", picture, Tolerance::default())
            .unwrap();
    }

    #[test]
    fn a_picture_without_reference_is_written_for_review() {
        let sandbox = Sandbox::new();
        match verdict(&sandbox, &gray(100)) {
            Err(GoldenError::Missing { actual, .. }) => assert!(actual.exists()),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn an_accepted_picture_becomes_the_reference() {
        let sandbox = Sandbox::new();
        accept(&sandbox, &gray(100));
        assert!(verdict(&sandbox, &gray(100)).is_ok());
    }

    #[test]
    fn differences_nobody_sees_are_tolerated() {
        let sandbox = Sandbox::new();
        accept(&sandbox, &gray(100));
        assert!(verdict(&sandbox, &gray(102)).is_ok());
    }

    #[test]
    fn a_visible_change_leaves_the_picture_and_its_difference() {
        let sandbox = Sandbox::new();
        accept(&sandbox, &gray(100));
        let mut changed = gray(100);
        changed.put_pixel(3, 4, Rgba([255, 0, 0, 255]));
        match verdict(&sandbox, &changed) {
            Err(GoldenError::Different {
                ratio, difference, ..
            }) => {
                assert!((ratio - 1.0 / 400.0).abs() < 1e-6);
                let red = image::open(difference).unwrap().into_rgba8();
                assert_eq!(red.get_pixel(3, 4).0, [220, 30, 50, 255]);
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn a_picture_of_another_size_is_refused() {
        let sandbox = Sandbox::new();
        accept(&sandbox, &gray(100));
        let larger = RgbaImage::new(21, 20);
        assert!(matches!(
            verdict(&sandbox, &larger),
            Err(GoldenError::Size { .. })
        ));
    }

    #[test]
    fn the_hidden_colour_of_transparent_pixels_does_not_count() {
        assert!(distance([255, 0, 0, 0], [0, 0, 255, 0]) < 1e-6);
        assert!(distance([255, 0, 0, 0], [255, 0, 0, 255]) > 0.2);
    }
}
