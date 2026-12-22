//! Address and state of a live folder.

use crate::Element;
use crate::stage::lettering;
use crate::view::View;
use crate::words::Words;
use solstice_application::features::folders::{FeedEditor, FeedProblem, FolderCommand};
use solstice_domain::web_address::brief_address;
use solstice_ui::controls::{
    ButtonLook, Tokens, button, dialog, progress_ring, text_input, with_problem,
};
use solstice_ui::prelude::*;
use std::borrow::Cow;

type Written = Cow<'static, str>;

const WIDTH: f32 = 420.0;
/// More feeds than that scroll.
const TALLEST: f32 = 260.0;

pub(crate) fn view(view: &View<'_>, editor: &FeedEditor) -> Element {
    let tokens = &view.look.on_panel();
    let words = view.words;
    let cancel = button(tokens, ButtonLook::Plain, words.editor_cancel())
        .on_click(FolderCommand::CancelFeed.into());
    let url = editor.url.clone();
    let follow = button(tokens, ButtonLook::Primary, words.feed_follow())
        .disabled(editor.checking || url.trim().is_empty())
        .on_click(FolderCommand::SaveFeed { url }.into());
    dialog(tokens, title(view, editor), FolderCommand::CancelFeed.into())
        .width(WIDTH)
        .body(lettering::muted(tokens, words.feed_editor_note()))
        .body(address(tokens, words, editor))
        .body(progress(tokens, words, editor))
        .action(cancel)
        .action(follow)
        .element()
        .key("feed-editor")
}

fn title(view: &View<'_>, editor: &FeedEditor) -> Written {
    let words = view.words;
    let workspace = view.state.workspace_of(view.window);
    let folder = editor.folder.and_then(|folder| workspace.folder(folder));
    match folder {
        None => words.feed_editor_new(),
        Some(folder) if folder.feed.is_some() => words.feed_editor_edit(),
        // An ordinary folder is about to become a live one.
        Some(folder) => words.feed_editor_for(&folder.name),
    }
}

fn address(tokens: &Tokens, words: Words, editor: &FeedEditor) -> Element {
    let field = text_field(editor.url.clone())
        .placeholder(words.feed_address_hint())
        .select_all_on_focus()
        .on_change(|url| FolderCommand::DraftFeed(url).into())
        .on_submit(|url| FolderCommand::SaveFeed { url }.into());
    let field = text_input(tokens, words.feed_address(), field).autofocus();
    let problem = editor.problem.map(|problem| match problem {
        FeedProblem::NotAnAddress => words.feed_not_an_address(),
        FeedProblem::Unreachable => words.feed_unreachable(),
        FeedProblem::NotAFeed => words.feed_not_a_feed(),
    });
    column()
        .shrink(0.0)
        .gap(6.0)
        .margin_top(6.0)
        .child(lettering::label(tokens, words.feed_address()).decorative())
        .child(with_problem(tokens, field, problem))
}

/// What came out of the address so far.
fn progress(tokens: &Tokens, words: Words, editor: &FeedEditor) -> Element {
    let checking = editor.checking.then(|| {
        row()
            .key("checking")
            .shrink(0.0)
            .gap(8.0)
            .live()
            .presence(Presence::fade().collapse(), motion::ROWS)
            .child(progress_ring(tokens, words.feed_checking(), None).square(16.0))
            .child(lettering::muted(tokens, words.feed_checking()).decorative())
    });
    let found = (!editor.found.is_empty()).then(|| {
        let feeds = editor.found.iter();
        let feeds = feeds.map(|(title, url)| {
            choice(tokens, title, url).disabled(editor.checking)
        });
        column()
            .key("found")
            .shrink(0.0)
            .gap(6.0)
            .presence(Presence::fade().collapse(), motion::ROWS)
            .child(lettering::body(tokens, words.feed_found()).live())
            .child(
                column()
                    .role(Role::List)
                    .label(words.feed_found())
                    .arrow_keys(ArrowKeys::VERTICAL)
                    .max_height(TALLEST)
                    .scroll_y()
                    .gap(4.0)
                    .children(feeds),
            )
    });
    column().shrink(0.0).children(checking).children(found)
}

/// A feed that the page announces. Some have no title: the address says enough.
fn choice(tokens: &Tokens, title: &str, url: &str) -> Element {
    let colors = tokens.colors;
    let address = brief_address(url).into_owned();
    let titled = !title.trim().is_empty();
    let name = if titled {
        title.trim().to_owned()
    } else {
        address.clone()
    };
    let follow = FolderCommand::SaveFeed { url: url.to_owned() };
    row()
        .key(url.to_owned())
        .role(Role::Button)
        .label(name.clone())
        .description(address.clone())
        .shrink(0.0)
        .gap(10.0)
        .padding_x(10.0)
        .padding_y(8.0)
        .radius(tokens.shapes.control_radius)
        .fill(colors.surface)
        .transition(motion::TOUCH)
        .when_hovered(|s| s.fill(colors.pressed))
        .when_disabled(|s| s.opacity(0.5))
        .when_focus_visible(|s| s.border(2.0, colors.accent))
        .on_click(follow.into())
        .child(
            icon("rss")
                .square(18.0)
                .shrink(0.0)
                .color(colors.accent)
                .decorative(),
        )
        .child(
            column()
                .fill_space()
                .min_width(0.0)
                .child(lettering::body(tokens, name).weight(500).truncate())
                .children(titled.then(|| lettering::code(tokens, address).truncate())),
        )
}
