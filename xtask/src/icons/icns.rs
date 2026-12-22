//! Apple's container of icons: blocks made of a name, a length and a picture.

use super::Icon;
use crate::failure::Result;

/// Pictures in PNG, by side in pixels. The same picture serves a size and the double of its half.
const PNG: [([u8; 4], u32); 8] = [
    (*b"ic07", 128),
    (*b"ic08", 256),
    (*b"ic09", 512),
    (*b"ic10", 1024),
    (*b"ic11", 32),
    (*b"ic12", 64),
    (*b"ic13", 256),
    (*b"ic14", 512),
];
/// Finder does not take PNG for the smallest sizes of an application, only bare pixels.
const PIXELS: [([u8; 4], u32); 2] = [(*b"ic04", 16), (*b"ic05", 32)];
/// Longest run of bytes that one mark can announce.
const RUN: usize = 128;

pub(super) fn encode(icon: &Icon) -> Result<Vec<u8>> {
    let mut blocks = Vec::new();
    for (name, side) in PIXELS {
        block(&mut blocks, name, &planes(&icon.pixels(side)?));
    }
    for (name, side) in PNG {
        block(&mut blocks, name, &icon.png(side)?);
    }
    let mut file = Vec::new();
    block(&mut file, *b"icns", &blocks);
    Ok(file)
}

fn block(file: &mut Vec<u8>, name: [u8; 4], content: &[u8]) {
    let length = content.len() + 8;
    file.extend(name);
    file.extend((length as u32).to_be_bytes());
    file.extend(content);
}

/// Alpha, red, green then blue of the whole picture. The format compresses repeated bytes; here
/// every run announces that it is written in full, which readers accept.
fn planes(pixels: &[[u8; 4]]) -> Vec<u8> {
    let mut bytes = b"ARGB".to_vec();
    for channel in [3, 0, 1, 2] {
        let plane: Vec<u8> = pixels.iter().map(|pixel| pixel[channel]).collect();
        for run in plane.chunks(RUN) {
            bytes.push((run.len() - 1) as u8);
            bytes.extend(run);
        }
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads the blocks of a container back.
    fn blocks(mut file: &[u8]) -> Vec<(&[u8], &[u8])> {
        let mut found = Vec::new();
        while let Some((name, rest)) = file.split_first_chunk::<4>() {
            let (length, rest) = rest.split_first_chunk::<4>().unwrap();
            let (content, rest) = rest.split_at(u32::from_be_bytes(*length) as usize - 8);
            found.push((&name[..], content));
            file = rest;
        }
        found
    }

    #[test]
    fn every_block_holds_a_picture_of_the_side_its_name_says() {
        let file = encode(&Icon::of_the_brand().unwrap()).unwrap();
        let outer = blocks(&file);
        assert_eq!((outer.len(), outer[0].0), (1, &b"icns"[..]));
        let sides: Vec<_> = blocks(outer[0].1)
            .into_iter()
            .filter(|(_, content)| !content.starts_with(b"ARGB"))
            .map(|(name, content)| (name, image::load_from_memory(content).unwrap().width()))
            .collect();
        // The last four are for screens with twice as many pixels: 16, 32, 128 and 256 points.
        let expected: [(&[u8], u32); 8] = [
            (b"ic07", 128),
            (b"ic08", 256),
            (b"ic09", 512),
            (b"ic10", 1024),
            (b"ic11", 32),
            (b"ic12", 64),
            (b"ic13", 256),
            (b"ic14", 512),
        ];
        assert_eq!(sides, expected);
    }

    #[test]
    fn the_smallest_sizes_are_four_planes_of_bare_pixels() {
        let pixels: Vec<[u8; 4]> = (0..200).map(|index| [index, 1, 2, 3]).collect();
        let bytes = planes(&pixels);
        let mut rest = bytes.strip_prefix(b"ARGB").unwrap();
        let mut plain: Vec<u8> = Vec::new();
        while let Some((&mark, after)) = rest.split_first() {
            assert!(mark < 128, "greater marks announce a repetition");
            let (run, after) = after.split_at(usize::from(mark) + 1);
            plain.extend(run);
            rest = after;
        }
        let red: Vec<u8> = (0..200).collect();
        assert_eq!(plain[..200], [3; 200]);
        assert_eq!(plain[200..400], red);
        assert_eq!(plain[400..], [[1; 200], [2; 200]].concat());
    }
}
