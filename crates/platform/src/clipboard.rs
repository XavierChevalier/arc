//! The clipboard of the system.

#[cfg(target_os = "linux")]
use crate::linux::page_clipboard::{self, Copied, PageClipboard};
use arboard::{Error, ImageData, Set};
use image::{ImageFormat, ImageReader, Limits, RgbaImage};
use solstice_application::ports::system::{Clipboard, ClipboardContent, SystemError};
use std::borrow::Cow;
use std::io::Cursor;

/// Pictures come from any application: a small file may announce an enormous size.
const MAX_SIDE: u32 = 16_384;

/// Must live as long as the application: on Linux, what was copied is served by this process.
/// There it also carries what pages copy and paste, from the moment it is made.
pub struct SystemClipboard {
    /// Opened on first use, and again after a failure: the display server may come and go.
    connection: Option<arboard::Clipboard>,
    #[cfg(target_os = "linux")]
    pages: Option<PageClipboard>,
}

impl Default for SystemClipboard {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for SystemClipboard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SystemClipboard").finish_non_exhaustive()
    }
}

impl SystemClipboard {
    pub fn new() -> Self {
        Self {
            connection: None,
            #[cfg(target_os = "linux")]
            pages: PageClipboard::open(),
        }
    }

    fn with<T>(
        &mut self,
        work: impl FnOnce(&mut arboard::Clipboard) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let mut connection = match self.connection.take() {
            Some(connection) => connection,
            None => arboard::Clipboard::new()?,
        };
        let result = work(&mut connection);
        if !matches!(result, Err(Error::Unknown { .. })) {
            self.connection = Some(connection);
        }
        result
    }

    fn read<T>(
        &mut self,
        work: impl FnOnce(&mut arboard::Clipboard) -> Result<T, Error>,
    ) -> Result<Option<T>, SystemError> {
        match self.with(work) {
            Ok(content) => Ok(Some(content)),
            Err(Error::ContentNotAvailable | Error::ConversionFailure) => Ok(None),
            Err(error) => Err(failure(&error)),
        }
    }

    fn copy(
        &mut self,
        work: impl FnOnce(&mut arboard::Clipboard) -> Result<(), Error>,
    ) -> Result<(), SystemError> {
        self.with(work).map_err(|error| failure(&error))?;
        #[cfg(target_os = "linux")]
        if let Some(pages) = &self.pages {
            pages.interface_copied();
        }
        Ok(())
    }
}

impl Clipboard for SystemClipboard {
    fn read_text(&mut self) -> Result<Option<String>, SystemError> {
        #[cfg(target_os = "linux")]
        if let Some(Copied::InPage(content)) = self.pages.as_ref().map(PageClipboard::copied) {
            return Ok(content.as_ref().and_then(page_clipboard::text));
        }
        self.read(arboard::Clipboard::get_text)
    }

    fn read_image(&mut self) -> Result<Option<Vec<u8>>, SystemError> {
        #[cfg(target_os = "linux")]
        if let Some(Copied::InPage(content)) = self.pages.as_ref().map(PageClipboard::copied) {
            let png = content.as_ref().and_then(page_clipboard::picture);
            // Pages say what they want: only a real picture goes further.
            return png.map(|png| encode_png(&decode_png(png)?)).transpose();
        }
        self.read(arboard::Clipboard::get_image)?
            .map(|image| encode_png(&image))
            .transpose()
    }

    fn write(&mut self, content: ClipboardContent) -> Result<(), SystemError> {
        match content {
            ClipboardContent::Text(text) => self.copy(|clipboard| clipboard.set_text(text)),
            ClipboardContent::Image(png) => {
                let image = decode_png(&png)?;
                self.copy(|clipboard| clipboard.set_image(image))
            }
        }
    }

    fn write_secret(&mut self, text: &str) -> Result<(), SystemError> {
        self.copy(|clipboard| confidential(clipboard.set()).text(text))
    }
}

#[cfg(target_os = "macos")]
fn confidential(set: Set<'_>) -> Set<'_> {
    use arboard::SetExtApple;
    set.exclude_from_history()
}

#[cfg(target_os = "linux")]
fn confidential(set: Set<'_>) -> Set<'_> {
    use arboard::SetExtLinux;
    set.exclude_from_history()
}

fn failure(error: &Error) -> SystemError {
    SystemError::Failed(error.to_string())
}

fn unusable(error: impl std::fmt::Display) -> SystemError {
    SystemError::Failed(format!("the picture cannot be used: {error}"))
}

fn encode_png(image: &ImageData<'_>) -> Result<Vec<u8>, SystemError> {
    let (width, height) = (image.width as u32, image.height as u32);
    let pixels = RgbaImage::from_raw(width, height, image.bytes.to_vec())
        .ok_or_else(|| unusable("wrong size"))?;
    let mut png = Cursor::new(Vec::new());
    pixels
        .write_to(&mut png, ImageFormat::Png)
        .map_err(unusable)?;
    Ok(png.into_inner())
}

fn decode_png(png: &[u8]) -> Result<ImageData<'static>, SystemError> {
    let mut reader = ImageReader::with_format(Cursor::new(png), ImageFormat::Png);
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    reader.limits(limits);
    let pixels = reader.decode().map_err(unusable)?.into_rgba8();
    Ok(ImageData {
        width: pixels.width() as usize,
        height: pixels.height() as usize,
        bytes: Cow::Owned(pixels.into_raw()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(width: usize, height: usize) -> ImageData<'static> {
        let bytes: Vec<u8> = (0..width * height * 4).map(|i| i as u8).collect();
        ImageData {
            width,
            height,
            bytes: bytes.into(),
        }
    }

    #[test]
    fn a_picture_survives_the_trip_through_a_file() {
        let original = picture(3, 2);
        let decoded = decode_png(&encode_png(&original).unwrap()).unwrap();
        assert_eq!((decoded.width, decoded.height), (3, 2));
        assert_eq!(decoded.bytes, original.bytes);
    }

    #[test]
    fn a_picture_of_the_wrong_size_is_refused() {
        let wrong = ImageData {
            width: 100,
            ..picture(2, 2)
        };
        assert!(encode_png(&wrong).is_err());
    }

    #[test]
    fn something_else_than_a_picture_is_refused() {
        assert!(decode_png(b"GIF89a").is_err());
    }

    #[test]
    fn an_enormous_picture_is_refused_before_it_takes_memory() {
        let mut png = encode_png(&picture(1, 1)).unwrap();
        // The width follows the signature and the first chunk header.
        png[16..20].copy_from_slice(&u32::MAX.to_be_bytes());
        assert!(decode_png(&png).is_err());
    }
}
