//! Comparison of pictures with references kept in `tests/golden`.
//!
//! References are made on the software rasteriser so that every machine agrees. Two pictures are
//! compared as an eye would: small differences of colour do not count, nor do a few stray pixels.
//! Pixels that differ next to one another are no strays, however large the picture around them:
//! they are a letter, a box or a line that is missing.
//!
//! Run the tests with `UPDATE_GOLDEN=1` to accept what they draw as the new references, and look
//! at them before committing.

mod comparison;

use comparison::Comparison;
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
    /// How many of those pixels may be close to one another. A full stop is made of four.
    pub together: u32,
}

impl Default for Tolerance {
    fn default() -> Self {
        Self {
            threshold: 0.02,
            ratio: 0.0005,
            together: 3,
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
        /// Where most of them are, for those who look at the pictures.
        around: (u32, u32),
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
                around,
                actual,
                difference,
            } => write!(
                formatter,
                "{:.3} % of the pixels differ, most of them around {around:?}; compare {} and {}",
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
            return Self::accept(&reference, actual, tolerance);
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
        if comparison.is_within(tolerance) {
            return Ok(());
        }
        Err(GoldenError::Different {
            ratio: comparison.ratio(),
            around: comparison.crowd.around,
            actual: self.write_output(name, "actual", actual)?,
            difference: self.write_output(name, "diff", &comparison.picture)?,
        })
    }

    /// Rewrites a reference, unless the current one is still close enough: accepting everything
    /// must not touch the files of unrelated tests.
    fn accept(
        reference: &Path,
        actual: &RgbaImage,
        tolerance: Tolerance,
    ) -> Result<(), GoldenError> {
        let is_current = reference.exists()
            && image::open(reference).is_ok_and(|expected| {
                let expected = expected.into_rgba8();
                expected.dimensions() == actual.dimensions()
                    && Comparison::between(&expected, actual, tolerance.threshold / 4.0).different
                        == 0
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

    /// As large as a window.
    fn screen() -> RgbaImage {
        RgbaImage::from_pixel(1280, 800, Rgba([244, 245, 250, 255]))
    }

    fn paint(picture: &mut RgbaImage, spots: impl IntoIterator<Item = (u32, u32)>) {
        for (x, y) in spots {
            picture.put_pixel(x, y, Rgba([22, 23, 43, 255]));
        }
    }

    #[test]
    fn a_word_missing_from_a_large_picture_is_seen() {
        let sandbox = Sandbox::new();
        let mut with_word = screen();
        // The strokes of a short word: fewer pixels than the share a whole window may lose.
        let strokes = (0..40).step_by(4);
        paint(
            &mut with_word,
            strokes.flat_map(|x| (0..10).map(move |y| (600 + x, 303 + y))),
        );
        accept(&sandbox, &with_word);
        match verdict(&sandbox, &screen()) {
            Err(GoldenError::Different { around, .. }) => {
                assert!((590..640).contains(&around.0), "{around:?}");
                assert!((290..313).contains(&around.1), "{around:?}");
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn a_full_stop_missing_from_a_large_picture_is_seen() {
        let sandbox = Sandbox::new();
        let mut with_stop = screen();
        paint(&mut with_stop, [(79, 564), (80, 564), (79, 565), (80, 565)]);
        accept(&sandbox, &with_stop);
        assert!(matches!(
            verdict(&sandbox, &screen()),
            Err(GoldenError::Different { .. })
        ));
    }

    #[test]
    fn a_thin_line_missing_from_a_large_picture_is_seen() {
        let sandbox = Sandbox::new();
        let mut with_line = screen();
        paint(&mut with_line, (100..300).map(|x| (x, 799)));
        accept(&sandbox, &with_line);
        assert!(matches!(
            verdict(&sandbox, &screen()),
            Err(GoldenError::Different { .. })
        ));
    }

    #[test]
    fn stray_pixels_far_from_one_another_are_tolerated() {
        let sandbox = Sandbox::new();
        accept(&sandbox, &screen());
        let mut dusty = screen();
        paint(&mut dusty, (0..100).map(|dust| (dust * 12, dust * 8)));
        assert!(verdict(&sandbox, &dusty).is_ok());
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
}
