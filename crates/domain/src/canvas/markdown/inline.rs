//! Emphasis, code and links inside a block.
//!
//! One pass from left to right. What may turn out to be emphasis or a link is kept on a stack
//! until it is closed; whatever is still there at the end was plain text.

use super::Inline;
use super::address::{address_length, target, without_sentence_marks};

/// Marks opened inside each other beyond this are text. Bounds both recursion and the search for
/// an opening mark.
const MAX_OPEN: usize = 24;

const SPECIAL: [char; 9] = ['\\', '\n', '`', '*', '_', '[', ']', '<', 'h'];

pub(super) fn parse(text: &str) -> Vec<Inline> {
    let mut parser = Parser {
        text,
        at: 0,
        root: Vec::new(),
        open: Vec::new(),
        missing_fences: Vec::new(),
    };
    while parser.at < text.len() {
        parser.step();
    }
    while let Some(index) = parser.open.len().checked_sub(1) {
        parser.give_up(index);
    }
    parser.root
}

struct Parser<'a> {
    text: &'a str,
    at: usize,
    root: Vec<Inline>,
    open: Vec<Frame>,
    /// Lengths of the runs of backquotes known not to be closed further on.
    missing_fences: Vec<usize>,
}

struct Frame {
    opener: Opener,
    content: Vec<Inline>,
}

#[derive(Clone, Copy, PartialEq)]
enum Opener {
    /// Stars or underscores still to be closed.
    Run { mark: char, count: usize },
    /// Links do not nest: a bracket around a link is just a bracket.
    Bracket { may_be_link: bool },
}

impl Parser<'_> {
    fn step(&mut self) {
        let rest = &self.text[self.at..];
        let Some(symbol) = rest.chars().next() else {
            return;
        };
        match symbol {
            '\\' => self.escape(rest),
            '\n' => {
                self.at += 1;
                self.push(Inline::Break);
            }
            '`' => self.code(rest),
            '*' | '_' => self.run(rest, symbol),
            '[' if self.open.len() < MAX_OPEN => {
                self.at += 1;
                self.open.push(Frame {
                    opener: Opener::Bracket { may_be_link: true },
                    content: Vec::new(),
                });
            }
            ']' => self.close_bracket(rest),
            '<' => self.enclosed_address(rest),
            'h' => self.bare_address(rest),
            _ => self.take_text(rest),
        }
    }

    /// Everything up to the next special character, whatever the first one is.
    fn take_text(&mut self, rest: &str) {
        let first = rest.chars().next().map_or(0, char::len_utf8);
        let more = rest[first..].find(SPECIAL).unwrap_or(rest.len() - first);
        self.at += first + more;
        self.push_text(&rest[..first + more]);
    }

    fn escape(&mut self, rest: &str) {
        match rest[1..].chars().next() {
            Some(symbol) if symbol.is_ascii_punctuation() => {
                self.at += 2;
                self.push_text(&rest[1..2]);
            }
            // An older way to ask for the line break that is kept anyway.
            Some('\n') => self.at += 1,
            _ => self.take_text(rest),
        }
    }

    fn code(&mut self, rest: &str) {
        let content = rest.trim_start_matches('`');
        let length = rest.len() - content.len();
        let Some(end) = self.closing_fence(content, length) else {
            self.at += length;
            self.push_text(&rest[..length]);
            return;
        };
        self.at += 2 * length + end;
        let code = content[..end].replace('\n', " ");
        // One blank on each side lets code start or end with a backquote.
        let inner = code
            .strip_prefix(' ')
            .and_then(|code| code.strip_suffix(' '))
            .filter(|code| !code.trim().is_empty());
        self.push(Inline::Code(inner.unwrap_or(&code).to_owned()));
    }

    fn closing_fence(&mut self, content: &str, length: usize) -> Option<usize> {
        if self.missing_fences.contains(&length) {
            return None;
        }
        let mut from = 0;
        while let Some(start) = content[from..].find('`').map(|found| from + found) {
            let after = content[start..].trim_start_matches('`');
            from = content.len() - after.len();
            if from - start == length {
                return Some(start);
            }
        }
        self.missing_fences.push(length);
        None
    }

    fn run(&mut self, rest: &str, mark: char) {
        let after = rest.trim_start_matches(mark);
        let mut left = rest.len() - after.len();
        let (can_open, can_close) = flanking(
            mark,
            self.text[..self.at].chars().next_back(),
            after.chars().next(),
        );
        self.at += left;
        while can_close
            && left > 0
            && let Some(index) = self.opening_run(mark)
        {
            left -= self.close_run(index, mark, left);
        }
        if left == 0 {
            return;
        }
        if can_open && self.open.len() < MAX_OPEN {
            self.open.push(Frame {
                opener: Opener::Run { mark, count: left },
                content: Vec::new(),
            });
        } else {
            self.push_text(&rest[..left]);
        }
    }

    /// The last run of that mark still open. A bracket still open hides those before it: links
    /// bind tighter than emphasis.
    fn opening_run(&self, mark: char) -> Option<usize> {
        self.open
            .iter()
            .enumerate()
            .rev()
            .take_while(|(_, frame)| matches!(frame.opener, Opener::Run { .. }))
            .find(|(_, frame)| matches!(frame.opener, Opener::Run { mark: m, .. } if m == mark))
            .map(|(index, _)| index)
    }

    /// Closes one level of emphasis and returns how many marks it took.
    fn close_run(&mut self, index: usize, mark: char, available: usize) -> usize {
        self.give_up_above(index);
        let Some(mut frame) = self.open.pop() else {
            return available;
        };
        let Opener::Run { count, .. } = frame.opener else {
            return available;
        };
        let taken = count.min(available).min(2);
        let content = std::mem::take(&mut frame.content);
        let emphasised = if taken == 2 {
            Inline::Strong(content)
        } else {
            Inline::Emphasis(content)
        };
        if count > taken {
            self.open.push(Frame {
                opener: Opener::Run {
                    mark,
                    count: count - taken,
                },
                content: vec![emphasised],
            });
        } else {
            self.push(emphasised);
        }
        taken
    }

    fn close_bracket(&mut self, rest: &str) {
        let bracket = self
            .open
            .iter()
            .rposition(|frame| matches!(frame.opener, Opener::Bracket { .. }));
        let Some(index) = bracket else {
            self.take_text(rest);
            return;
        };
        let may_be_link = self.open[index].opener == Opener::Bracket { may_be_link: true };
        let Some((target, length)) = target(&rest[1..]).filter(|_| may_be_link) else {
            self.give_up(index);
            self.take_text(rest);
            return;
        };
        self.give_up_above(index);
        let content = self.open.pop().map(|frame| frame.content);
        for frame in &mut self.open {
            if let Opener::Bracket { may_be_link } = &mut frame.opener {
                *may_be_link = false;
            }
        }
        self.at += 1 + length;
        self.push(Inline::Link {
            target: target.to_owned(),
            content: content.unwrap_or_default(),
        });
    }

    /// `<https://example.org>`
    fn enclosed_address(&mut self, rest: &str) {
        let inside = &rest[1..];
        let address = address_length(inside)
            .filter(|length| inside[*length..].starts_with('>'))
            .map(|length| &inside[..length]);
        if let Some(address) = address {
            self.at += address.len() + 2;
            self.push_address(address);
        } else {
            self.take_text(rest);
        }
    }

    fn bare_address(&mut self, rest: &str) {
        let before = self.text[..self.at].chars().next_back();
        let starts_a_word = before.is_none_or(|c| !c.is_alphanumeric());
        let Some(length) = address_length(rest).filter(|_| starts_a_word) else {
            self.take_text(rest);
            return;
        };
        let mut address = &rest[..length];
        if self.in_brackets() {
            address = address.split(']').next().unwrap_or(address);
        }
        let address = without_sentence_marks(address);
        self.at += address.len();
        self.push_address(address);
    }

    fn in_brackets(&self) -> bool {
        self.open
            .iter()
            .any(|frame| matches!(frame.opener, Opener::Bracket { .. }))
    }

    /// An address inside brackets is the text of the link they may form.
    fn push_address(&mut self, address: &str) {
        if self.in_brackets() {
            self.push_text(address);
        } else {
            self.push(Inline::Link {
                target: address.to_owned(),
                content: vec![Inline::Text(address.to_owned())],
            });
        }
    }

    fn give_up_above(&mut self, index: usize) {
        while self.open.len() > index + 1 {
            self.give_up(self.open.len() - 1);
        }
    }

    /// The mark that opened this frame was plain text after all.
    fn give_up(&mut self, index: usize) {
        let frame = self.open.remove(index);
        let parent = match index.checked_sub(1) {
            Some(below) => &mut self.open[below].content,
            None => &mut self.root,
        };
        match frame.opener {
            Opener::Run { mark, count } => append_text(parent, &mark.to_string().repeat(count)),
            Opener::Bracket { .. } => append_text(parent, "["),
        }
        for inline in frame.content {
            append(parent, inline);
        }
    }

    fn current(&mut self) -> &mut Vec<Inline> {
        match self.open.last_mut() {
            Some(frame) => &mut frame.content,
            None => &mut self.root,
        }
    }

    fn push(&mut self, inline: Inline) {
        self.current().push(inline);
    }

    fn push_text(&mut self, text: &str) {
        append_text(self.current(), text);
    }
}

fn append(content: &mut Vec<Inline>, inline: Inline) {
    match inline {
        Inline::Text(text) => append_text(content, &text),
        other => content.push(other),
    }
}

/// Neighbouring texts are one.
fn append_text(content: &mut Vec<Inline>, text: &str) {
    if let Some(Inline::Text(last)) = content.last_mut() {
        last.push_str(text);
    } else if !text.is_empty() {
        content.push(Inline::Text(text.to_owned()));
    }
}

/// Whether a run of marks can open and close emphasis, given what surrounds it. Underscores do
/// nothing inside a word, or `snake_case_names` would be a mess.
fn flanking(mark: char, before: Option<char>, after: Option<char>) -> (bool, bool) {
    let is_blank = |c: Option<char>| c.is_none_or(char::is_whitespace);
    let is_mark = |c: Option<char>| c.is_some_and(|c| !c.is_alphanumeric() && !c.is_whitespace());
    let opens = !is_blank(after) && (!is_mark(after) || is_blank(before) || is_mark(before));
    let closes = !is_blank(before) && (!is_mark(before) || is_blank(after) || is_mark(after));
    if mark == '_' {
        (
            opens && (!closes || is_mark(before)),
            closes && (!opens || is_mark(after)),
        )
    } else {
        (opens, closes)
    }
}
