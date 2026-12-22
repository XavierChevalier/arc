//! Cutting a note into blocks, line by line.

use super::{Block, ListItem, Task, inline};

/// Quotes and lists nested deeper than this are read as text. Keeps recursion bounded.
const MAX_DEPTH: usize = 16;
/// A tab goes as far as this many spaces.
const TAB: usize = 4;

/// What remains to be read of a line. Always the end of the original one, which is how a position
/// in the source is found again.
#[derive(Clone, Copy)]
struct Line<'a> {
    number: usize,
    /// Position of the end of the line in the source.
    end: usize,
    text: &'a str,
    /// What follows the box of a task is text, whatever it looks like.
    plain: bool,
}

/// How the first line of a block looks like.
enum Opening<'a> {
    Heading { level: u8, title: &'a str },
    Fence(Fence<'a>),
    Rule,
    Quote,
    Item(Marker),
}

struct Fence<'a> {
    symbol: char,
    length: usize,
    language: &'a str,
}

#[derive(Clone, Copy)]
struct Marker {
    /// The bullet, or what follows the number. Another symbol starts another list.
    symbol: char,
    number: Option<u64>,
    /// Columns before the marker, and before the content.
    indent: usize,
    content: usize,
    is_empty: bool,
}

pub(super) fn parse(source: &str) -> Vec<Block> {
    let mut end = 0;
    let lines: Vec<Line<'_>> = source
        .split('\n')
        .enumerate()
        .map(|(number, raw)| {
            let text = raw.strip_suffix('\r').unwrap_or(raw);
            let line = Line {
                number,
                end: end + text.len(),
                text,
                plain: false,
            };
            end += raw.len() + 1;
            line
        })
        .collect();
    blocks(&lines, 0)
}

fn blocks(lines: &[Line<'_>], depth: usize) -> Vec<Block> {
    let mut found = Vec::new();
    let mut rest = lines;
    while let Some(first) = rest.first() {
        if first.is_blank() {
            rest = &rest[1..];
            continue;
        }
        let opening = first.opening().filter(|_| depth < MAX_DEPTH);
        let (block, used) = match opening {
            Some(Opening::Heading { level, title }) => {
                let content = inline::parse(title);
                (Block::Heading { level, content }, 1)
            }
            Some(Opening::Rule) => (Block::Rule, 1),
            Some(Opening::Fence(fence)) => code(rest, &fence),
            Some(Opening::Quote) => quote(rest, depth),
            Some(Opening::Item(marker)) => list(rest, marker, depth),
            None => paragraph(rest, depth),
        };
        found.push(block);
        rest = rest.get(used..).unwrap_or_default();
    }
    found
}

/// Goes on until a blank line or another block. `lines` starts with a line of text.
fn paragraph(lines: &[Line<'_>], depth: usize) -> (Block, usize) {
    let interrupted = |line: &Line<'_>| match line.opening() {
        None => false,
        // "2024. A good year" in the middle of a text is not a list.
        Some(Opening::Item(marker)) => !marker.is_empty && marker.number.is_none_or(|n| n == 1),
        Some(_) => true,
    };
    let more = lines[1..]
        .iter()
        .take_while(|line| !line.is_blank() && (depth >= MAX_DEPTH || !interrupted(line)))
        .count();
    let used = 1 + more;
    let text: Vec<&str> = lines[..used].iter().map(|line| line.text.trim()).collect();
    (Block::Paragraph(inline::parse(&text.join("\n"))), used)
}

/// A block left open goes on to the end.
fn code(lines: &[Line<'_>], fence: &Fence<'_>) -> (Block, usize) {
    let indent = lines[0].indent();
    let content = lines[1..]
        .iter()
        .take_while(|line| !fence.is_closed_by(line.text));
    let text: Vec<&str> = content
        .map(|line| line.without_indent(indent).text)
        .collect();
    let used = (text.len() + 2).min(lines.len());
    let block = Block::Code {
        language: (!fence.language.is_empty()).then(|| fence.language.to_owned()),
        text: text.join("\n"),
    };
    (block, used)
}

fn quote(lines: &[Line<'_>], depth: usize) -> (Block, usize) {
    let content: Vec<Line<'_>> = lines.iter().map_while(Line::quoted).collect();
    (Block::Quote(blocks(&content, depth + 1)), content.len())
}

fn list(lines: &[Line<'_>], first: Marker, depth: usize) -> (Block, usize) {
    let mut items = Vec::new();
    let mut used = 0;
    let mut next = Some(first);
    while let Some(marker) = next {
        let (item, length) = list_item(&lines[used..], marker, depth);
        items.push(item);
        used += length;
        // Blank lines may separate items, but do not belong to the list after the last one.
        let blank = lines[used..].iter().take_while(|l| l.is_blank()).count();
        next = match lines.get(used + blank).and_then(Line::opening) {
            Some(Opening::Item(marker)) if marker.symbol == first.symbol => {
                used += blank;
                Some(marker)
            }
            _ => None,
        };
    }
    let start = first.number;
    (Block::List { start, items }, used)
}

fn list_item(lines: &[Line<'_>], marker: Marker, depth: usize) -> (ListItem, usize) {
    let mut first = lines[0].without_columns(marker.content);
    let task = first.task();
    if task.is_some() {
        first.text = first.text.get(3..).unwrap_or_default().trim_start();
        first.plain = true;
    }
    let mut content = vec![first];
    // Blank lines only count if something of the item follows.
    let mut used = 1;
    for (index, line) in lines.iter().enumerate().skip(1) {
        if line.is_blank() {
            content.push(*line);
        } else if line.belongs_to(marker) {
            content.push(line.without_indent(marker.content));
            used = index + 1;
        } else {
            break;
        }
    }
    content.truncate(used);
    let content = blocks(&content, depth + 1);
    (ListItem { task, content }, used)
}

impl<'a> Line<'a> {
    fn is_blank(&self) -> bool {
        self.text.trim().is_empty()
    }

    /// Width of the blank before the text, in columns.
    fn indent(&self) -> usize {
        self.text
            .chars()
            .map_while(|c| match c {
                ' ' => Some(1),
                '\t' => Some(TAB),
                _ => None,
            })
            .sum()
    }

    /// The line without its first columns, as long as they are blank.
    fn without_indent(self, columns: usize) -> Self {
        let mut left = columns;
        let text = self.text.trim_start_matches(|c| {
            let width = match c {
                ' ' => 1,
                '\t' => TAB,
                _ => return false,
            };
            let goes = left > 0;
            left = left.saturating_sub(width);
            goes
        });
        Self { text, ..self }
    }

    /// The line without its first columns, whatever they hold: a list marker is only made of
    /// characters one column wide.
    fn without_columns(self, columns: usize) -> Self {
        let mut left = columns;
        let text = self.text.trim_start_matches(|c| {
            let goes = left > 0;
            left = left.saturating_sub(if c == '\t' { TAB } else { 1 });
            goes
        });
        Self { text, ..self }
    }

    /// The content of a quoted line, `None` if it is not one.
    fn quoted(&self) -> Option<Self> {
        let text = self.text.trim_start().strip_prefix('>')?;
        let text = text.strip_prefix(' ').unwrap_or(text);
        Some(Self { text, ..*self })
    }

    fn opening(&self) -> Option<Opening<'a>> {
        if self.plain {
            return None;
        }
        let text = self.text.trim();
        // A rule may look like a list of empty lists: "- - -".
        if is_rule(text) {
            return Some(Opening::Rule);
        }
        if text.starts_with('>') {
            return Some(Opening::Quote);
        }
        heading(text)
            .or_else(|| Fence::opened_by(text).map(Opening::Fence))
            .or_else(|| self.marker().map(Opening::Item))
    }

    fn marker(&self) -> Option<Marker> {
        let text = self.text.trim_start();
        let digits = text.bytes().take_while(u8::is_ascii_digit).count();
        let symbol = text[digits..].chars().next()?;
        let number = match symbol {
            '-' | '*' | '+' if digits == 0 => None,
            // Longer numbers are more likely to be data than the start of a list.
            '.' | ')' if (1..10).contains(&digits) => Some(text[..digits].parse().ok()?),
            _ => return None,
        };
        let after = &text[digits + 1..];
        if !after.is_empty() && !after.starts_with([' ', '\t']) {
            return None;
        }
        let blank = Self {
            text: after,
            ..*self
        }
        .indent();
        let is_empty = after.trim().is_empty();
        // Content far away is content that starts with blanks.
        let gap = if is_empty || blank > TAB { 1 } else { blank };
        let indent = self.indent();
        Some(Marker {
            symbol,
            number,
            indent,
            content: indent + digits + 1 + gap,
            is_empty,
        })
    }

    /// Aligned with the content of the item, or a list indented a little less: few people count
    /// columns.
    fn belongs_to(&self, marker: Marker) -> bool {
        let indent = self.indent();
        indent >= marker.content
            || (indent >= marker.indent + 2 && matches!(self.opening(), Some(Opening::Item(_))))
    }

    /// The box at the start of the content of an item.
    fn task(&self) -> Option<Task> {
        let [b'[', mark, b']', rest @ ..] = self.text.as_bytes() else {
            return None;
        };
        let done = match mark {
            b' ' => false,
            b'x' | b'X' => true,
            _ => return None,
        };
        matches!(rest, [] | [b' ' | b'\t', ..]).then_some(Task {
            done,
            line: self.number,
            mark: self.end - self.text.len() + 1,
        })
    }
}

impl<'a> Fence<'a> {
    fn opened_by(text: &'a str) -> Option<Self> {
        let symbol = text.chars().next().filter(|c| matches!(c, '`' | '~'))?;
        let language = text.trim_start_matches(symbol);
        let length = text.len() - language.len();
        // Three backquotes closed on the same line are inline code.
        let is_inline = symbol == '`' && language.contains('`');
        (length >= 3 && !is_inline).then_some(Self {
            symbol,
            length,
            language: language.trim(),
        })
    }

    fn is_closed_by(&self, line: &str) -> bool {
        let line = line.trim();
        line.len() >= self.length && line.chars().all(|c| c == self.symbol)
    }
}

fn heading(text: &str) -> Option<Opening<'_>> {
    let title = text.trim_start_matches('#');
    let level = text.len() - title.len();
    let is_heading =
        (1..=6).contains(&level) && (title.is_empty() || title.starts_with([' ', '\t']));
    if !is_heading {
        return None;
    }
    // "## Title ##" may be closed, but "C#" keeps its sharp.
    let open = title.trim_end_matches('#');
    let is_closed = open.is_empty() || open.ends_with([' ', '\t']);
    Some(Opening::Heading {
        level: level as u8,
        title: if is_closed { open } else { title }.trim(),
    })
}

fn is_rule(text: &str) -> bool {
    let Some(symbol) = text.chars().next().filter(|c| matches!(c, '-' | '*' | '_')) else {
        return false;
    };
    text.chars().all(|c| c == symbol || c == ' ' || c == '\t')
        && text.chars().filter(|c| *c == symbol).count() >= 3
}
