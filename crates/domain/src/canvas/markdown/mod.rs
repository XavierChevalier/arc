//! The part of Markdown that notes use, as a tree.
//!
//! Headings, paragraphs, quotes, rules, fenced code, lists and tasks; emphasis, code and links. It
//! follows `CommonMark` with a few simplifications that suit notes: a line break is always kept,
//! indentation alone never makes code, and a block only goes on with lines that are marked or
//! indented as part of it. Any text is a valid note: what is not understood is shown as written.

mod address;
mod block;
mod inline;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    Heading {
        /// From 1 to 6.
        level: u8,
        content: Vec<Inline>,
    },
    Paragraph(Vec<Inline>),
    Code {
        language: Option<String>,
        text: String,
    },
    List {
        /// Number of the first item, for a numbered list.
        start: Option<u64>,
        items: Vec<ListItem>,
    },
    Quote(Vec<Block>),
    Rule,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListItem {
    pub task: Option<Task>,
    pub content: Vec<Block>,
}

/// A box to tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Task {
    pub done: bool,
    /// Line of the note it is written on, counted from 0. There is at most one per line.
    pub line: usize,
    /// Where the mark between the brackets is, in bytes.
    mark: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Inline {
    Text(String),
    Emphasis(Vec<Inline>),
    Strong(Vec<Inline>),
    Code(String),
    Link {
        /// As written: it may be anything, and has to be checked before it is opened.
        target: String,
        content: Vec<Inline>,
    },
    Break,
}

pub fn parse(source: &str) -> Vec<Block> {
    block::parse(source)
}

/// The source with the task of a line ticked, or unticked. `None` if that line has no task.
pub(super) fn with_task_toggled(source: &str, line: usize) -> Option<String> {
    let task = find_task(&parse(source), line)?;
    let mut toggled = source.to_owned();
    let mark = if task.done { " " } else { "x" };
    toggled.replace_range(task.mark..=task.mark, mark);
    Some(toggled)
}

fn find_task(blocks: &[Block], line: usize) -> Option<Task> {
    blocks.iter().find_map(|block| match block {
        Block::Quote(content) => find_task(content, line),
        Block::List { items, .. } => items.iter().find_map(|item| {
            item.task
                .filter(|task| task.line == line)
                .or_else(|| find_task(&item.content, line))
        }),
        _ => None,
    })
}

impl Block {
    /// The words without any mark, for titles, search and previews.
    pub fn plain_text(&self) -> String {
        let mut text = String::new();
        self.write_text(&mut text);
        text
    }

    fn write_text(&self, out: &mut String) {
        match self {
            Self::Heading { content, .. } | Self::Paragraph(content) => {
                write_inlines(content, out);
            }
            Self::Code { text, .. } => out.push_str(text),
            Self::List { items, .. } => {
                write_blocks(items.iter().flat_map(|item| &item.content), out);
            }
            Self::Quote(content) => write_blocks(content, out),
            Self::Rule => {}
        }
    }
}

fn write_blocks<'a>(blocks: impl IntoIterator<Item = &'a Block>, out: &mut String) {
    for (index, block) in blocks.into_iter().enumerate() {
        if index > 0 {
            out.push('\n');
        }
        block.write_text(out);
    }
}

fn write_inlines(content: &[Inline], out: &mut String) {
    for inline in content {
        match inline {
            Inline::Text(text) | Inline::Code(text) => out.push_str(text),
            Inline::Emphasis(content) | Inline::Strong(content) | Inline::Link { content, .. } => {
                write_inlines(content, out);
            }
            Inline::Break => out.push('\n'),
        }
    }
}

#[cfg(test)]
mod tests;
