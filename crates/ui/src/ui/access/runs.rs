//! The text of a field, line by line and letter by letter, so that a screen reader can follow the
//! caret.

use super::describe::bounds;
use super::node_id;
use crate::element::ElementId;
use crate::scene::Rect;
use crate::text::CaretMap;
use crate::ui::Ui;
use crate::ui::field::{FieldState, LaidOut};
use accesskit::{Action, NodeId, Role, TextDirection, TextPosition, TextSelection};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

/// A line of a field: its place in the displayed text, and the lengths of its letters.
pub(super) struct Run {
    pub id: NodeId,
    bytes: Range<usize>,
    letters: Vec<u8>,
}

impl Run {
    /// The number of letters before a place of the text.
    fn letters_before(&self, at: usize) -> usize {
        let mut end = self.bytes.start;
        let passed = self.letters.iter().take_while(|length| {
            end += usize::from(**length);
            end <= at
        });
        passed.count()
    }

    pub(super) fn place_of(&self, letter: usize) -> usize {
        let passed = self
            .letters
            .iter()
            .take(letter)
            .map(|length| usize::from(*length));
        self.bytes.start + passed.sum::<usize>()
    }
}

/// The lines of the displayed text. Each one keeps the line break that ends it, as assistive
/// technologies expect.
pub(super) fn runs(field: ElementId, laid_out: &LaidOut) -> Vec<Run> {
    let text = &laid_out.display.text;
    let lines = &laid_out.paragraph.lines;
    let ends = lines
        .iter()
        .skip(1)
        .map(|line| line.bytes.start)
        .chain([text.len()]);
    let runs = lines.iter().zip(ends).zip(0..).map(|((line, end), rank)| {
        let bytes = line.bytes.start.min(end)..end;
        let letters = text.get(bytes.clone()).unwrap_or_default().graphemes(true);
        // A single letter longer than this is not a letter anyone writes.
        let letters = letters.map(|letter| u8::try_from(letter.len()).unwrap_or(u8::MAX));
        Run {
            id: node_id(ElementId::positional(field, rank)),
            letters: letters.collect(),
            bytes,
        }
    });
    runs.collect()
}

impl<M: Clone + 'static> Ui<M> {
    /// Completes the description of a field, and describes its lines.
    pub(super) fn describe_field(
        &self,
        id: ElementId,
        access: &mut accesskit::Node,
    ) -> Vec<(NodeId, accesskit::Node)> {
        let Some(field) = self.tree.find(id).and_then(|node| node.field.as_ref()) else {
            return Vec::new();
        };
        access.set_placeholder(field.placeholder.as_ref());
        if field.is_editable() {
            access.add_action(Action::SetValue);
            access.add_action(Action::ReplaceSelectedText);
        } else {
            access.set_read_only();
        }
        access.add_action(Action::SetTextSelection);
        let described = self.with_map(id, |laid_out, map| {
            let runs = runs(id, laid_out);
            access.set_children(runs.iter().map(|run| run.id).collect::<Vec<_>>());
            if let Some(selection) = self.text_selection(id, laid_out, &runs) {
                access.set_text_selection(selection);
            }
            let place = &self.tree.nodes[laid_out.leaf].place;
            let origin = [
                place.rect.x + laid_out.area.x,
                place.rect.y + laid_out.area.y,
            ];
            let lines = runs.iter().enumerate();
            let nodes = lines.map(|(line, run)| {
                let (mut node, local) = describe_run(run, line, &map);
                let rect = Rect {
                    x: local.x + origin[0],
                    y: local.y + origin[1],
                    ..local
                };
                node.set_bounds(bounds(place.transform.apply_rect(rect)));
                (run.id, node)
            });
            nodes.collect()
        });
        described.unwrap_or_default()
    }

    fn text_selection(
        &self,
        id: ElementId,
        laid_out: &LaidOut,
        runs: &[Run],
    ) -> Option<TextSelection> {
        let editor = &self.memory.get::<FieldState>(id)?.editor;
        let position = |at: usize| {
            let at = laid_out.display.from_value(editor.text(), at);
            let run = runs.iter().rev().find(|run| run.bytes.start <= at)?;
            Some(TextPosition {
                node: run.id,
                character_index: run.letters_before(at),
            })
        };
        let selection = editor.selection();
        Some(TextSelection {
            anchor: position(selection.anchor)?,
            focus: position(selection.caret)?,
        })
    }
}

fn describe_run(run: &Run, line: usize, map: &CaretMap<'_>) -> (accesskit::Node, Rect) {
    let mut node = accesskit::Node::new(Role::TextRun);
    let text = map.text.get(run.bytes.clone()).unwrap_or_default();
    node.set_value(text);
    node.set_character_lengths(run.letters.clone());
    let words = text.split_word_bound_indices();
    let words = words.filter(|(_, word)| !word.trim().is_empty());
    let starts = words.map(|(start, _)| run.letters_before(run.bytes.start + start));
    let starts: Vec<u8> = starts
        .filter_map(|start| u8::try_from(start).ok())
        .collect();
    node.set_word_starts(starts);

    let Some(line) = map.paragraph.lines.get(line) else {
        return (node, Rect::default());
    };
    let backwards = line.rtl;
    node.set_text_direction(if backwards {
        TextDirection::RightToLeft
    } else {
        TextDirection::LeftToRight
    });
    let start = map.caret(run.bytes.start);
    let left = if backwards {
        start.x - line.width
    } else {
        start.x
    };
    let edge = |letter: usize| {
        let at = run.place_of(letter);
        if at >= line.bytes.end {
            return line.width;
        }
        (map.caret(at).x - start.x).abs()
    };
    let edges: Vec<f32> = (0..=run.letters.len()).map(edge).collect();
    node.set_character_positions(edges[..run.letters.len()].to_vec());
    let widths = edges.windows(2).map(|pair| (pair[1] - pair[0]).max(0.0));
    node.set_character_widths(widths.collect::<Vec<f32>>());
    (node, Rect::new(left, line.top, line.width, line.height))
}
