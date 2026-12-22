//! What a file is, for its icon.

use solstice_ui::controls::Colors;
use solstice_ui::prelude::Color;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Picture,
    Music,
    Video,
    Document,
    Table,
    Package,
    Program,
    Code,
    Unknown,
}

impl Kind {
    /// The name of the file is trusted first: servers often call everything a stream of bytes.
    pub(super) fn of(file_name: &str, mime_type: &str) -> Self {
        let extension = file_name
            .rsplit_once('.')
            .map(|(_, extension)| extension.to_ascii_lowercase());
        extension
            .and_then(|extension| by_extension(&extension))
            .or_else(|| by_type(mime_type))
            .unwrap_or(Self::Unknown)
    }

    pub(super) const fn icon(self) -> &'static str {
        match self {
            Self::Picture => "picture",
            Self::Music => "music",
            Self::Video => "video",
            Self::Document => "book",
            Self::Table => "grid",
            Self::Package => "package",
            Self::Program => "bolt",
            Self::Code => "code",
            Self::Unknown => "file",
        }
    }

    pub(super) const fn color(self, colors: &Colors) -> Color {
        match self {
            Self::Picture | Self::Video => colors.accent,
            Self::Music => colors.danger,
            Self::Document => colors.info,
            Self::Table | Self::Code => colors.success,
            Self::Package | Self::Program => colors.warning,
            Self::Unknown => colors.text_muted,
        }
    }
}

fn by_extension(extension: &str) -> Option<Kind> {
    let kind = match extension {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "avif" | "svg" | "heic" | "bmp" | "ico"
        | "tif" | "tiff" => Kind::Picture,
        "mp3" | "flac" | "wav" | "ogg" | "opus" | "m4a" | "aac" => Kind::Music,
        "mp4" | "mkv" | "mov" | "webm" | "avi" | "m4v" => Kind::Video,
        "pdf" | "epub" | "doc" | "docx" | "odt" | "rtf" | "txt" | "md" | "pages" => Kind::Document,
        "csv" | "xls" | "xlsx" | "ods" | "numbers" => Kind::Table,
        "zip" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "zst" | "7z" | "rar" | "iso" => Kind::Package,
        "dmg" | "pkg" | "deb" | "rpm" | "appimage" | "flatpak" | "exe" | "msi" | "jar" => {
            Kind::Program
        }
        "js" | "ts" | "json" | "html" | "css" | "xml" | "rs" | "py" | "c" | "h" | "sh" => {
            Kind::Code
        }
        _ => return None,
    };
    Some(kind)
}

fn by_type(mime_type: &str) -> Option<Kind> {
    let kind = match mime_type.split_once('/')? {
        ("image", _) => Kind::Picture,
        ("audio", _) => Kind::Music,
        ("video", _) => Kind::Video,
        ("text", _) | ("application", "pdf") => Kind::Document,
        ("application", "zip" | "gzip") => Kind::Package,
        _ => return None,
    };
    Some(kind)
}
