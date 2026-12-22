//! A board and what the user is doing with it.

use super::Tool;
use super::lettering;
use solstice_domain::canvas::{
    Board, BoardEditor, Edit, Guide, Handle, Shape, ShapeId, ShapeKind, Viewport,
};
use solstice_domain::geometry::{Point, Rect};
use solstice_domain::theme::{Rgb, brand};
use solstice_domain::time::Timestamp;
use std::collections::BTreeSet;

/// Less than this, and a line is lost on the paper.
const VISIBLE: f32 = 1.4;

/// How the next shape will look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pen {
    pub color: Rgb,
    pub fill: Option<Rgb>,
    pub stroke_width: f32,
    pub font_size: f32,
}

impl Default for Pen {
    fn default() -> Self {
        Self {
            color: brand::INK,
            fill: None,
            stroke_width: 3.0,
            font_size: 20.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct BoardSession {
    pub(crate) editor: BoardEditor,
    pub tool: Tool,
    pub pen: Pen,
    pub viewport: Viewport,
    pub selection: BTreeSet<ShapeId>,
    pub writing: Option<Writing>,
    pub gesture: Option<Gesture>,
    /// Where the button went down last, on the board.
    pub(super) pressed: Point,
    /// The board changed since it was last handed over to be saved.
    unsaved: bool,
}

/// The text being typed on the board.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Writing {
    /// A text that starts there. It becomes a shape with its first letter.
    New {
        at: Point,
    },
    Shape(ShapeId),
}

/// What the held pointer does. Positions are on the board, unless told otherwise.
#[derive(Clone, Debug, PartialEq)]
pub enum Gesture {
    Panning {
        /// In pixels of the canvas: the board moves under the pointer.
        last: Point,
    },
    Selecting {
        from: Point,
        area: Rect,
        /// What was selected before, when adding to it.
        kept: BTreeSet<ShapeId>,
    },
    Moving {
        grab: Point,
        /// Around the selection when the gesture started.
        from: Rect,
        /// What a click without movement leaves selected.
        clicked: Option<ShapeId>,
        guides: Vec<Guide>,
    },
    Resizing {
        handle: Handle,
        grab: Point,
        from: Rect,
        guides: Vec<Guide>,
    },
    Aiming {
        arrow: ShapeId,
        end: ArrowEnd,
    },
    Drawing {
        points: Vec<Point>,
    },
    Shaping {
        from: Point,
        to: Point,
    },
}

impl Gesture {
    /// The lines to show while something is aligned.
    pub fn guides(&self) -> &[Guide] {
        match self {
            Self::Moving { guides, .. } | Self::Resizing { guides, .. } => guides,
            _ => &[],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ArrowEnd {
    Tail,
    Head,
}

/// What the selection can be held by, on the board.
#[derive(Clone, Debug, PartialEq)]
pub enum Grips {
    Frame { frame: Rect, handles: Vec<Handle> },
    Ends { tail: Point, head: Point },
}

impl Pen {
    /// Ink on light paper, frost on dark paper, or any colour that shows.
    fn suit(&mut self, paper: Rgb) {
        if self.color.contrast(paper) < VISIBLE {
            self.color = if paper.contrast(brand::INK) >= paper.contrast(brand::FROST) {
                brand::INK
            } else {
                brand::FROST
            };
        }
    }
}

impl BoardSession {
    pub fn new(board: Board) -> Self {
        let mut session = Self {
            editor: BoardEditor::new(board),
            tool: Tool::default(),
            pen: Pen::default(),
            viewport: Viewport::default(),
            selection: BTreeSet::new(),
            writing: None,
            gesture: None,
            pressed: Point::default(),
            unsaved: false,
        };
        session.suit_paper();
        session
    }

    /// To be called when the paper may have changed.
    pub(super) fn suit_paper(&mut self) {
        let paper = self.board().background;
        self.pen.suit(paper);
    }

    pub fn board(&self) -> &Board {
        self.editor.board()
    }

    pub fn can_undo(&self) -> bool {
        self.editor.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.editor.can_redo()
    }

    pub fn updated_at(&self) -> Timestamp {
        self.board().updated_at
    }

    /// From bottom to top.
    pub fn selected_shapes(&self) -> impl Iterator<Item = &Shape> {
        let shapes = self.board().shapes.iter();
        shapes.filter(|shape| self.selection.contains(&shape.id))
    }

    /// The text of the shape being typed in, empty for a new one.
    pub fn written(&self) -> Option<&str> {
        match self.writing? {
            Writing::New { .. } => Some(""),
            Writing::Shape(id) => match &self.board().shape(id)?.kind {
                ShapeKind::Text { text, .. } => Some(text),
                _ => None,
            },
        }
    }

    pub fn grips(&self) -> Option<Grips> {
        /// A side shorter than this, in pixels, has no handle in its middle: it would be under
        /// those of the corners.
        const ROOM_FOR_SIDES: f32 = 40.0;
        if self.writing.is_some() {
            return None;
        }
        let frame = self.editor.board().frame_of(&self.selected_ids())?;
        let only = Some(&self.selection).filter(|selection| selection.len() == 1);
        let only = only.and_then(|_| self.selected_shapes().next());
        if let Some(arrow) = only.filter(|shape| matches!(shape.kind, ShapeKind::Arrow)) {
            let (tail, head) = arrow.ends();
            return Some(Grips::Ends { tail, head });
        }
        let is_text = only.is_some_and(|shape| matches!(shape.kind, ShapeKind::Text { .. }));
        let zoom = self.viewport.zoom;
        let wide = frame.width * zoom >= ROOM_FOR_SIDES;
        let high = frame.height * zoom >= ROOM_FOR_SIDES;
        let handles = Handle::ALL.into_iter().filter(|handle| match handle {
            // Lines decide of the height of a text.
            Handle::Top | Handle::Bottom => wide && !is_text,
            Handle::Left | Handle::Right => high || is_text,
            _ => true,
        });
        Some(Grips::Frame {
            frame,
            handles: handles.collect(),
        })
    }

    pub(super) fn selected_ids(&self) -> Vec<ShapeId> {
        self.selection.iter().copied().collect()
    }

    /// Every change of the board goes through here, to be saved.
    pub(super) fn apply(&mut self, edit: Edit, now: Timestamp) -> Vec<ShapeId> {
        self.unsaved = true;
        self.editor.apply(edit, now)
    }

    /// Makes one step of the history out of several edits, unless a gesture already does.
    pub(super) fn in_one_step(&mut self, change: impl FnOnce(&mut Self)) {
        let grouped = self.writing.is_some() || self.gesture.is_some();
        if !grouped {
            self.editor.begin_group();
        }
        change(self);
        if !grouped {
            self.editor.end_group();
        }
    }

    /// Whether there is something to save, told once. The middle of a gesture is not.
    pub(super) fn take_result(&mut self) -> bool {
        self.gesture.is_none() && std::mem::take(&mut self.unsaved)
    }

    /// Marks a change made straight to the editor.
    pub(super) const fn changed(&mut self) {
        self.unsaved = true;
    }

    /// Gives the selected texts the height of their lines. Those whose width follows their
    /// letters (`loose`) keep doing so.
    pub(super) fn fit_texts(&mut self, loose: &[ShapeId], now: Timestamp) {
        let fits: Vec<Edit> = self
            .selected_shapes()
            .filter_map(|shape| {
                let ShapeKind::Text { text, font_size } = &shape.kind else {
                    return None;
                };
                let width = (!loose.contains(&shape.id)).then_some(shape.bounds.width);
                let size = lettering::room(text, *font_size, width);
                Some(Edit::Fit { id: shape.id, size })
            })
            .collect();
        for fit in fits {
            self.apply(fit, now);
        }
    }

    /// The selected texts nobody gave a width to.
    pub(super) fn loose_texts(&self) -> Vec<ShapeId> {
        self.selected_shapes()
            .filter(|shape| is_loose(shape))
            .map(|shape| shape.id)
            .collect()
    }
}

/// Whether the width of a text is the one of its letters.
pub(super) fn is_loose(shape: &Shape) -> bool {
    const CLOSE: f32 = 0.5;
    match &shape.kind {
        ShapeKind::Text { text, font_size } => {
            let natural = lettering::room(text, *font_size, None).width;
            (natural - shape.bounds.width).abs() < CLOSE
        }
        _ => false,
    }
}
