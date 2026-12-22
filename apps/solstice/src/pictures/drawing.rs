//! Icons given as drawings (SVG).

use super::decode::{Bitmap, DecodeError};
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{ImageHrefResolver, Options, Resolvers, Tree};

const LONGEST_TEXT: usize = 256 * 1024;
const MOST_ELEMENTS: usize = 1_000;
/// Parts of a drawing can use other parts, which use others: each level multiplies the work.
const MOST_REFERENCES: usize = 8;
/// Where a drawing starts, after comments and declarations.
const PREAMBLE: usize = 4 * 1024;

/// The text of a drawing, if this is one.
pub(super) fn recognise(bytes: &[u8]) -> Option<&str> {
    let start = bytes.iter().position(|byte| !byte.is_ascii_whitespace())?;
    let is_markup = bytes[start..].starts_with(b"<") || bytes.starts_with(b"\xef\xbb\xbf");
    let beginning = &bytes[..bytes.len().min(PREAMBLE)];
    let is_drawing = is_markup && beginning.windows(4).any(|word| word == b"<svg");
    is_drawing.then(|| std::str::from_utf8(bytes).ok())?
}

pub(super) fn draw(text: &str, side: u32) -> Result<Bitmap, DecodeError> {
    if !is_reasonable(text) {
        return Err(DecodeError::TooMuch);
    }
    let resolvers = Resolvers {
        // A drawing may name other files, even some of this computer.
        image_href: ImageHrefResolver {
            resolve_data: Box::new(|_, _, _, _| None),
            resolve_string: Box::new(|_, _, _| None),
        },
    };
    let tree = Tree::from_str(text, &Options::default(), &resolvers)
        .map_err(|error| DecodeError::Damaged(error.to_string()))?;
    let size = tree.size();
    let scale = side as f32 / size.width().max(size.height());
    let pixels = |length: f32| ((length * scale).round() as u32).clamp(1, side);
    let (width, height) = (pixels(size.width()), pixels(size.height()));
    let mut picture = Pixmap::new(width, height).ok_or(DecodeError::Empty)?;
    let transform = Transform::from_scale(scale, scale);
    resvg::render(&tree, transform, &mut picture.as_mut());
    Ok(Bitmap {
        width,
        height,
        data: picture.take(),
    })
}

/// Whether drawing it takes a time that depends on its length only.
fn is_reasonable(text: &str) -> bool {
    if text.len() > LONGEST_TEXT || text.contains("<!ENTITY") {
        return false;
    }
    let names = || text.split('<').skip(1).map(element_name);
    let count = |wanted: &[&str]| names().filter(|name| wanted.contains(name)).count();
    let references = text.matches("url(").count() + count(&["use"]);
    // A style sheet applies one reference to any number of elements.
    let is_layered = count(&["use", "mask", "pattern", "filter"]) > 0 || count(&["clipPath"]) > 1;
    names().count() <= MOST_ELEMENTS
        && references <= MOST_REFERENCES
        && !(is_layered && count(&["style"]) > 0)
}

/// Without its prefix: `svg:use` is `use`.
fn element_name(tag: &str) -> &str {
    let end = tag.find(|c: char| c.is_whitespace() || matches!(c, '>' | '/'));
    let name = &tag[..end.unwrap_or(tag.len())];
    name.rsplit(':').next().unwrap_or(name)
}

#[cfg(test)]
mod tests {
    use super::super::decode::{DecodeError, decode};
    use super::*;
    use std::fmt::Write as _;

    fn svg(content: &str) -> String {
        format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 10 5'>{content}</svg>")
    }

    #[test]
    fn a_drawing_fills_the_size_it_is_given() {
        let text = svg("<rect width='10' height='5' fill='#00ff00'/>");
        let bitmap = decode(text.as_bytes(), 64).unwrap();
        assert_eq!((bitmap.width, bitmap.height), (64, 32));
        assert_eq!(bitmap.data[..4], [0, 255, 0, 255]);
    }

    #[test]
    fn a_page_that_contains_a_drawing_far_away_is_not_one() {
        let page = format!("<!doctype html>{}{}", " ".repeat(PREAMBLE), svg(""));
        assert_eq!(recognise(page.as_bytes()), None);
    }

    #[test]
    fn a_drawing_that_multiplies_itself_is_refused() {
        // Ten levels of ten copies each: ten billion squares.
        let mut content = "<g id='l0'><rect width='1' height='1'/></g>".to_owned();
        for level in 1..=10 {
            let copy = format!("<s:use href='#l{}'/>", level - 1).repeat(10);
            write!(content, "<g id='l{level}'>{copy}</g>").unwrap();
        }
        assert_eq!(
            decode(svg(&content).as_bytes(), 64),
            Err(DecodeError::TooMuch)
        );
    }

    #[test]
    fn a_drawing_with_layers_applied_by_a_style_sheet_is_refused() {
        let text = svg("<style>g{mask:url(#m)}</style><mask id='m'><g/></mask><g/>");
        assert_eq!(decode(text.as_bytes(), 64), Err(DecodeError::TooMuch));
    }

    #[test]
    fn usual_icons_are_not_refused() {
        let gradient = svg(
            "<defs><style>.a{fill:url(#g)}</style><linearGradient id='g'>\
             <stop stop-color='#fff'/></linearGradient><clipPath id='c'>\
             <rect width='10' height='5'/></clipPath></defs>\
             <g clip-path='url(#c)'><rect class='a' width='10' height='5'/></g>",
        );
        let bitmap = decode(gradient.as_bytes(), 32).unwrap();
        assert_eq!(bitmap.data[..4], [255, 255, 255, 255]);
    }

    #[test]
    fn a_drawing_cannot_show_a_file_of_this_computer() {
        let directory = tempfile::tempdir().unwrap();
        let secret = directory.path().join("secret.svg");
        std::fs::write(&secret, svg("<rect width='10' height='5' fill='red'/>")).unwrap();
        let image = format!("<image href='{}' width='10' height='5'/>", secret.display());
        let bitmap = decode(svg(&image).as_bytes(), 16).unwrap();
        assert!(bitmap.data.iter().all(|channel| *channel == 0));
    }
}
