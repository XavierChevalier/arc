use super::Paragraph;
use super::shaping::{break_lines, shape};
use crate::fingerprint::{FastMap, Fingerprint};
use crate::style::{Family, LineMode, Type};
use cosmic_text::{Buffer, FontSystem};
use std::collections::hash_map::Entry as Slot;
use std::hash::{Hash, Hasher};
use std::ops::Range;
use std::sync::Arc;

/// A text and what decides of its shape. The colour is not part of it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Request<'a> {
    pub text: &'a str,
    pub size: f32,
    pub line_height: f32,
    pub weight: u16,
    pub family: Family,
    pub lines: LineMode,
    /// Parts written with another weight.
    pub bold: &'a [(Range<usize>, u16)],
}

impl<'a> Request<'a> {
    pub(crate) fn new(text: &'a str, style: &Type, bold: &'a [(Range<usize>, u16)]) -> Self {
        Self {
            text,
            size: style.size,
            line_height: style.line_height,
            weight: style.weight,
            family: style.family,
            lines: style.lines,
            bold,
        }
    }
}

impl Hash for Request<'_> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.text.hash(state);
        self.size.to_bits().hash(state);
        self.line_height.to_bits().hash(state);
        self.weight.hash(state);
        self.family.hash(state);
        self.lines.hash(state);
        self.bold.hash(state);
    }
}

struct Entry {
    /// Compared on each hit, so that two texts with the same fingerprint are never confused.
    text: Box<str>,
    buffer: Buffer,
    natural: Arc<Paragraph>,
    /// The latest widths asked for: a text is measured at one or two of them per frame.
    fitted: Vec<(u32, Arc<Paragraph>)>,
    last_used: u64,
}

/// How much work texts have caused so far.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct TextWork {
    pub shaped: u64,
    pub shaped_bytes: u64,
    pub wrapped: u64,
}

/// Shapes texts, once.
pub(crate) struct TextEngine {
    system: FontSystem,
    entries: FastMap<u64, Entry>,
    frame: u64,
    work: TextWork,
}

impl TextEngine {
    /// Texts not shown for this many frames are forgotten.
    const PATIENCE: u64 = 240;
    const WIDTHS_KEPT: usize = 4;

    pub(super) fn new(system: FontSystem) -> Self {
        Self {
            system,
            entries: FastMap::default(),
            frame: 0,
            work: TextWork::default(),
        }
    }

    pub(super) fn font_system(&mut self) -> &mut FontSystem {
        &mut self.system
    }

    pub(crate) fn work(&self) -> TextWork {
        self.work
    }

    pub(crate) fn begin_frame(&mut self) {
        self.frame += 1;
        if self.frame.is_multiple_of(Self::PATIENCE) {
            let oldest = self.frame - Self::PATIENCE;
            self.entries.retain(|_, entry| entry.last_used >= oldest);
        }
    }

    /// The text with one line per paragraph.
    pub(crate) fn natural(&mut self, request: &Request<'_>) -> Arc<Paragraph> {
        self.entry(request).0.natural.clone()
    }

    /// The text broken or shortened to hold in `width`.
    pub(crate) fn fit(&mut self, request: &Request<'_>, width: f32) -> Arc<Paragraph> {
        let (entry, system, work) = self.entry(request);
        if entry.natural.width <= width || request.lines == LineMode::Single {
            return entry.natural.clone();
        }
        let width = width.max(0.0);
        let known = entry.fitted.iter().find(|(w, _)| *w == width.to_bits());
        if let Some((_, paragraph)) = known {
            return paragraph.clone();
        }
        work.wrapped += 1;
        let fitted = Arc::new(break_lines(system, &mut entry.buffer, request, Some(width)));
        if entry.fitted.len() == Self::WIDTHS_KEPT {
            entry.fitted.remove(0);
        }
        entry.fitted.push((width.to_bits(), fitted.clone()));
        fitted
    }

    /// The entry of a text, shaped if it is new, along with what it takes to break its lines.
    fn entry(&mut self, request: &Request<'_>) -> (&mut Entry, &mut FontSystem, &mut TextWork) {
        let (system, work) = (&mut self.system, &mut self.work);
        let mut create = || {
            let entry = Entry::new(system, request);
            let lines = entry.buffer.lines.iter();
            work.shaped += 1;
            work.shaped_bytes += lines.map(|line| line.text().len() as u64).sum::<u64>();
            entry
        };
        let entry = match self.entries.entry(Fingerprint::of(request)) {
            Slot::Vacant(slot) => slot.insert(create()),
            Slot::Occupied(slot) => {
                let entry = slot.into_mut();
                if *entry.text != *request.text {
                    *entry = create();
                }
                entry
            }
        };
        entry.last_used = self.frame;
        (entry, system, work)
    }
}

impl Entry {
    fn new(system: &mut FontSystem, request: &Request<'_>) -> Self {
        let mut buffer = shape(request);
        let natural = break_lines(system, &mut buffer, request, None);
        Self {
            text: request.text.into(),
            buffer,
            natural: Arc::new(natural),
            fitted: Vec::new(),
            last_used: 0,
        }
    }
}
