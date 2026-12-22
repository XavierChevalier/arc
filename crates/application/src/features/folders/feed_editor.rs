//! Following a feed: the address is read before anything is created. When it leads to a web page,
//! the feeds that page announces are proposed instead.

use super::{FeedEditor, FeedProblem, live};
use crate::asks::Purpose;
use crate::core::Context;
use crate::ports::system::{FetchError, Fetched};
use crate::ports::vocabulary::Text;
use crate::state::{Overlay, WindowKind};
use solstice_domain::feeds::{Feed, discover_feeds};
use solstice_domain::ids::{FolderId, SpaceId};
use solstice_domain::web_address::{TypedInput, TypingContext, classify, display_host, host_of};
use solstice_domain::workspace::{Destination, FeedSource, WorkspaceError};

const USUAL_REFRESH_MINUTES: u32 = 30;

pub(super) fn open(ctx: &mut Context<'_>, folder: Option<FolderId>) {
    let known = folder.map(|folder| ctx.state.workspace.folder(folder));
    let url = match known {
        Some(None) => return,
        Some(Some(folder)) => folder.feed.as_ref().map(|feed| feed.url.clone()),
        None => None,
    };
    stop_checking(ctx);
    let Some(window) = ctx.window_mut() else {
        return;
    };
    // Private tabs are forgotten with their window: there is nothing to follow there.
    if window.kind == WindowKind::Main {
        window.overlay = Some(Overlay::FeedEditor(FeedEditor {
            folder,
            url: url.unwrap_or_default(),
            ..FeedEditor::default()
        }));
    }
}

pub(super) fn change(ctx: &mut Context<'_>, text: String) {
    stop_checking(ctx);
    if let Some(editor) = editor_mut(ctx) {
        *editor = FeedEditor {
            folder: editor.folder,
            url: text,
            ..FeedEditor::default()
        };
    }
}

pub(super) fn cancel(ctx: &mut Context<'_>) {
    stop_checking(ctx);
    if editor_mut(ctx).is_some()
        && let Some(window) = ctx.window_mut()
    {
        window.overlay = None;
    }
}

fn stop_checking(ctx: &mut Context<'_>) {
    live::cancel(ctx, &Purpose::FeedDraft(ctx.window));
}

pub(super) fn submit(ctx: &mut Context<'_>, typed: &str) {
    stop_checking(ctx);
    let https_first = ctx.state.settings.https_first;
    let Some(editor) = editor_mut(ctx) else {
        return;
    };
    editor.problem = None;
    let announced = editor.found.iter().any(|(_, url)| url == typed);
    // A page could announce an address of the private network: the fetch must know who gave it.
    let from_page = announced.then(|| editor.url.clone());
    let Some(url) = web_address(typed, https_first) else {
        editor.problem = Some(FeedProblem::NotAnAddress);
        return;
    };
    if !announced {
        editor.url.clone_from(&url);
        editor.found.clear();
    }
    editor.checking = true;
    live::fetch(ctx, Purpose::FeedDraft(ctx.window), url, from_page);
}

fn web_address(typed: &str, https_first: bool) -> Option<String> {
    let context = TypingContext {
        https_first,
        home: None,
    };
    match classify(typed, context) {
        TypedInput::Address(url) if url.starts_with("http") => Some(url),
        _ => None,
    }
}

pub(super) fn receive(ctx: &mut Context<'_>, result: Result<Fetched, FetchError>) {
    let Some(editor) = editor_mut(ctx).filter(|editor| editor.checking) else {
        return;
    };
    editor.checking = false;
    let page = match result {
        Ok(page) => page,
        Err(error) => {
            editor.problem = Some(match error {
                FetchError::InvalidAddress => FeedProblem::NotAnAddress,
                _ => FeedProblem::Unreachable,
            });
            return;
        }
    };
    match live::read(&page) {
        Ok(feed) => follow(ctx, &feed, page.url),
        Err(problem) => {
            let html = String::from_utf8_lossy(&page.bytes);
            let links = discover_feeds(&html, &page.url).into_iter();
            let found: Vec<_> = links.map(|link| (link.title, link.url)).collect();
            if found.is_empty() {
                editor.problem = Some(problem);
            } else {
                editor.url = page.url;
                editor.found = found;
            }
        }
    }
}

fn follow(ctx: &mut Context<'_>, feed: &Feed, url: String) {
    let Some(space) = ctx.window().map(|window| window.space) else {
        return;
    };
    let edited = editor_mut(ctx).and_then(|editor| editor.folder);
    let edited = edited.filter(|folder| ctx.state.workspace.folder(*folder).is_some());
    let folder = match edited {
        Some(folder) => Ok(folder),
        None => create(ctx, space, feed, &url),
    };
    match folder {
        Ok(folder) => {
            // What was known, or on its way, is about the previous feed.
            live::forget(ctx, folder);
            let known = ctx.state.workspace.folder(folder);
            let before = known.and_then(|folder| folder.feed.as_ref());
            let refresh_minutes = before.map_or(USUAL_REFRESH_MINUTES, |it| it.refresh_minutes);
            let source = FeedSource {
                url,
                refresh_minutes,
            };
            // The folder exists: it was found or created above.
            let _ = ctx.state.workspace.set_feed(folder, Some(source));
            live::update(ctx, folder, &feed.entries);
        }
        Err(error) => ctx.explain(&error),
    }
    cancel(ctx);
}

/// A folder named after the feed, else after its site, at the top of the pinned items.
fn create(
    ctx: &mut Context<'_>,
    space: SpaceId,
    feed: &Feed,
    url: &str,
) -> Result<FolderId, WorkspaceError> {
    let site = host_of(url).map(|host| display_host(&host));
    let title = Some(feed.title.trim()).filter(|title| !title.is_empty());
    let name = title
        .map(str::to_owned)
        .or(site)
        .unwrap_or_else(|| ctx.text(&Text::NewLiveFolder));
    let state = &mut *ctx.state;
    let top = Destination::Pinned { space, index: 0 };
    state.workspace.create_folder(&mut state.ids, &name, top)
}

fn editor_mut<'a>(ctx: &'a mut Context<'_>) -> Option<&'a mut FeedEditor> {
    match &mut ctx.window_mut()?.overlay {
        Some(Overlay::FeedEditor(editor)) => Some(editor),
        _ => None,
    }
}
