//! Words with their emphasis, their code and their links.

use crate::Element;
use crate::library::parts::{disposition, focus_ring};
use crate::view::View;
use solstice_application::Command;
use solstice_application::features::notes::link_address;
use solstice_application::features::tabs::TabCommand;
use solstice_domain::canvas::markdown::Inline;
use solstice_domain::web_address::display_address;
use solstice_ui::prelude::*;

#[derive(Clone, Copy, Debug)]
pub(super) struct Lettering {
    pub size: f32,
    pub line: f32,
    pub weight: u16,
    pub color: Color,
}

impl Lettering {
    fn write(self, words: String) -> Element {
        text(words)
            .font(self.size, self.line)
            .weight(self.weight)
            .color(self.color)
    }

    /// Strong words stand out in a heading too.
    fn with_weight(self, weight: u16) -> Self {
        Self {
            weight: self.weight.max(weight),
            ..self
        }
    }
}

/// Lines that wrap. Links are elements of their own, so words with one are laid side by side.
pub(super) fn flow(view: &View<'_>, content: &[Inline], lettering: Lettering) -> Element {
    if let [Inline::Text(words)] = content {
        return lettering.write(words.clone());
    }
    let mut lines = Lines::default();
    write(view, content, lettering, &mut lines);
    column().children(lines.finish().into_iter().map(|line| {
        row()
            .wrap()
            // As wide as a space.
            .gap_x(lettering.size * 0.25)
            .min_height(lettering.line)
            .children(line.into_iter().map(|word| row().children(word)))
    }))
}

/// Pieces that no space separates: a link and the comma after it.
type Word = Vec<Element>;

#[derive(Default)]
struct Lines {
    done: Vec<Vec<Word>>,
    line: Vec<Word>,
    word: Word,
}

impl Lines {
    fn push(&mut self, piece: Element) {
        self.word.push(piece);
    }

    fn end_word(&mut self) {
        if !self.word.is_empty() {
            self.line.push(std::mem::take(&mut self.word));
        }
    }

    fn end_line(&mut self) {
        self.end_word();
        self.done.push(std::mem::take(&mut self.line));
    }

    fn finish(mut self) -> Vec<Vec<Word>> {
        self.end_line();
        self.done
    }
}

fn write(view: &View<'_>, content: &[Inline], lettering: Lettering, lines: &mut Lines) {
    for piece in content {
        match piece {
            Inline::Text(words) => write_words(words, lettering, lines),
            // The font has no italic: a little more weight says as much.
            Inline::Emphasis(content) => write(view, content, lettering.with_weight(550), lines),
            Inline::Strong(content) => write(view, content, lettering.with_weight(700), lines),
            Inline::Code(source) => lines.push(code(view, source, lettering)),
            Inline::Link { target, content } => match link_address(target) {
                Some(address) => lines.push(link(view, address, content, lettering)),
                None => write(view, content, lettering, lines),
            },
            Inline::Break => lines.end_line(),
        }
    }
}

fn write_words(words: &str, lettering: Lettering, lines: &mut Lines) {
    for (rank, word) in words.split(char::is_whitespace).enumerate() {
        if rank > 0 {
            lines.end_word();
        }
        if !word.is_empty() {
            lines.push(lettering.write(word.to_owned()));
        }
    }
}

fn code(view: &View<'_>, source: &str, lettering: Lettering) -> Element {
    text(source.to_owned())
        .mono()
        .font(lettering.size * 0.87, lettering.line - 5.0)
        .color(lettering.color)
        .padding_x(5.0)
        .radius(5.0)
        .fill(view.tokens().colors.hover)
}

fn link(view: &View<'_>, address: String, content: &[Inline], lettering: Lettering) -> Element {
    let colors = view.tokens().colors;
    let platform = view.state.environment.platform;
    let name = plain(content);
    let shown = display_address(&address).to_string();
    let target = address.clone();
    let open = move |click: Click| -> Command {
        let url = target.clone();
        let disposition = disposition(platform, click.modifiers);
        TabCommand::Open { url, disposition }.into()
    };
    let words = Lettering {
        color: colors.info,
        ..lettering
    };
    let link = words
        .write(name.clone())
        .role(Role::Link)
        .label(name)
        .description(shown)
        .tooltip(address)
        .radius(4.0)
        .cursor(Cursor::Pointer)
        .transition(motion::TOUCH)
        .when_hovered(|s| s.fill(colors.info.alpha(0.12)))
        .on_click_with(open);
    focus_ring(view.tokens(), link)
}

fn plain(content: &[Inline]) -> String {
    solstice_domain::canvas::markdown::Block::Paragraph(content.to_vec()).plain_text()
}
