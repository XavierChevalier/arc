//! What the user can ask for.

use super::Deed;
use super::world::{Pick, World};
use solstice_application::Command;
use solstice_application::features::browsing::PageCommand;
use solstice_application::features::command_bar::CommandBarCommand;
use solstice_application::features::find::FindCommand;
use solstice_application::features::folders::FolderCommand;
use solstice_application::features::library::LibraryCommand;
use solstice_application::features::media::MiniPlayerCommand;
use solstice_application::features::permissions::SiteCommand;
use solstice_application::features::preview::PreviewCommand;
use solstice_application::features::prompts::{Answer, PromptCommand};
use solstice_application::features::sidebar::{Renaming, SidebarCommand};
use solstice_application::features::spaces::{ProfileCommand, SpaceCommand};
use solstice_application::features::splits::SplitCommand;
use solstice_application::features::switcher::SwitcherCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_application::features::toasts::{Offer, Toast, ToastCommand};
use solstice_application::features::windows::WindowCommand;
use solstice_application::state::Overlay;
use solstice_domain::geometry::{Point, Rect};
use solstice_domain::ids::{PromptId, TabId, ToastId};
use solstice_domain::page::Disposition;
use solstice_domain::shortcuts::catalogue;
use solstice_domain::web_address::host_of;
use solstice_domain::workspace::{ArchiveAfter, Destination, FolderContent, SplitSide};

pub(super) const DISPOSITIONS: [Disposition; 7] = [
    Disposition::Current,
    Disposition::NewTab,
    Disposition::BackgroundTab,
    Disposition::Preview,
    Disposition::MiniWindow,
    Disposition::NewWindow,
    Disposition::Split,
];

const SIDES: [SplitSide; 4] = [
    SplitSide::Left,
    SplitSide::Right,
    SplitSide::Top,
    SplitSide::Bottom,
];

macro_rules! deeds {
    ($($name:literal => |$world:ident, $pick:ident| $act:expr;)+) => {
        /// A command from the front window.
        pub(super) const ALL: &[Deed] = &[$(Deed {
            name: $name,
            run: |$world, $pick| {
                let command: Command = $act.into();
                $world.send(command);
            },
        }),+];
    };
}

deeds! {
    "an action" => |w, p| Command::Action(action(p));
    "another action" => |w, p| Command::Action(action(p.other()));
    "open" => |w, p| TabCommand::Open {
        url: w.address(p),
        disposition: DISPOSITIONS[p.1 % DISPOSITIONS.len()],
    };
    "open a tab" => |w, p| TabCommand::Open {
        url: w.address(p),
        disposition: Disposition::NewTab,
    };
    "activate" => |w, p| TabCommand::Activate(w.item(p));
    "activate a tab" => |w, p| TabCommand::Activate(w.tab(p).into());
    "close" => |w, p| TabCommand::Close(w.item(p));
    "remove" => |w, p| TabCommand::Remove(w.item(p));
    "close the selection" => |w, _p| TabCommand::CloseSelection;
    "close the others" => |w, p| TabCommand::CloseOthers(w.item(p));
    "close below" => |w, p| TabCommand::CloseBelow(w.item(p));
    "clear the day" => |w, _p| TabCommand::ClearToday;
    "undo" => |w, _p| undo(w);
    "sort" => |w, _p| TabCommand::SortBySite;
    "reopen" => |w, _p| TabCommand::ReopenClosed;
    "duplicate" => |w, p| TabCommand::Duplicate(w.item(p));
    "pin" => |w, p| TabCommand::TogglePin(w.item(p));
    "favourite" => |w, p| TabCommand::ToggleFavorite(w.tab(p));
    "rename a row" => |w, p| TabCommand::Rename {
        item: w.item(p),
        name: "Renamed".into(),
    };
    "move" => |w, p| TabCommand::Move {
        items: vec![w.item(p), w.item(p.other())],
        to: destination(w, p),
    };
    "move to a space" => |w, p| TabCommand::MoveToSpace {
        items: vec![w.item(p)],
        space: w.space(p.other()),
    };
    "return home" => |w, p| TabCommand::ReturnHome(w.tab(p));
    "set the home" => |w, p| TabCommand::SetHome(w.tab(p));
    "unload" => |w, p| TabCommand::Unload(w.tab(p));
    "go to" => |w, p| on_page(w, p, PageCommand::Navigate(w.address_from(w.page(p), p.other())));
    "reload" => |w, p| on_page(w, p, PageCommand::Reload { ignore_cache: false });
    "follow a link" => |w, p| on_page(w, p, PageCommand::OpenLink {
        url: w.address_from(w.page(p), p.other()),
        disposition: DISPOSITIONS[p.1 % DISPOSITIONS.len()],
    });
    "switch the space" => |w, p| SpaceCommand::Switch(w.space(p));
    "next space" => |w, _p| SpaceCommand::Next;
    "swipe" => |w, p| SpaceCommand::Swipe(as_length(p.0) - 128.0);
    "end the swipe" => |w, p| SpaceCommand::EndSwipe(as_length(p.0) - 128.0);
    "new space" => |w, _p| SpaceCommand::StartCreating;
    "edit a space" => |w, p| SpaceCommand::StartEditing(w.space(p));
    "change the draft" => |w, p| draft(w, p);
    "save the draft" => |w, _p| SpaceCommand::SaveDraft;
    "move a space" => |w, p| SpaceCommand::Move { space: w.space(p), index: p.1 };
    "delete a space" => |w, p| SpaceCommand::Delete(w.space(p));
    "new profile" => |w, _p| ProfileCommand::Create { name: "Another".into() };
    "archive sooner" => |w, p| ProfileCommand::SetArchiveAfter {
        profile: w.profile(p),
        after: ArchiveAfter::TwelveHours,
    };
    "delete a profile" => |w, p| ProfileCommand::Delete(w.profile(p));
    "new folder" => |w, p| FolderCommand::Create { space: w.space(p) };
    "gather" => |w, p| FolderCommand::Wrap(vec![w.item(p), w.item(p.other())]);
    "fold" => |w, p| FolderCommand::Toggle(w.folder(p));
    "delete a folder" => |w, p| FolderCommand::Delete {
        folder: w.folder(p),
        content: if p.1 % 2 == 0 { FolderContent::Keep } else { FolderContent::Archive },
    };
    "follow a feed" => |w, p| FolderCommand::EditFeed((p.1 % 2 == 0).then(|| w.folder(p)));
    "save the feed" => |w, _p| FolderCommand::SaveFeed { url: "https://news.example/feed".into() };
    "stop a feed" => |w, p| FolderCommand::StopFeed(w.folder(p));
    "refresh a feed" => |w, p| FolderCommand::RefreshFeed(w.folder(p));
    "split" => |w, p| SplitCommand::With {
        target: w.item(p),
        tab: w.tab(p.other()),
        side: SIDES[p.1 % SIDES.len()],
    };
    "detach" => |w, p| SplitCommand::Detach(w.tab(p));
    "separate" => |w, p| SplitCommand::Separate(w.split(p));
    "resize the panes" => |w, p| SplitCommand::ResizeDivider {
        split: w.split(p),
        divider: p.1 % 3,
        position: as_length(p.1) / 256.0,
    };
    "turn the split" => |w, p| SplitCommand::ToggleAxis(w.split(p));
    "focus a pane" => |w, p| SplitCommand::FocusPane(w.tab(p));
    "move a pane" => |w, p| SplitCommand::MovePane { tab: w.tab(p), index: p.1 % 4 };
    "preview" => |w, p| PreviewCommand::Open { url: w.address(p) };
    "close the preview" => |w, _p| PreviewCommand::Close;
    "keep the preview" => |w, _p| PreviewCommand::Keep;
    "keep in a split" => |w, p| PreviewCommand::KeepInSplit(SIDES[p.0 % SIDES.len()]);
    "send to a space" => |w, p| PreviewCommand::SendToSpace(w.space(p));
    "show the player" => |w, p| MiniPlayerCommand::Show(w.page(p));
    "close the player" => |w, _p| MiniPlayerCommand::Close;
    "return to the film" => |w, _p| MiniPlayerCommand::Return;
    "drop the player" => |w, p| MiniPlayerCommand::Drop {
        player: Rect::new(as_length(p.0), as_length(p.1), 300.0, 200.0),
        velocity: Point::new(as_length(p.1), as_length(p.0)),
    };
    "resize the player" => |w, p| MiniPlayerCommand::Resize(as_length(p.0) * 4.0);
    "next recent tab" => |w, _p| SwitcherCommand::Next;
    "choose a recent tab" => |w, p| SwitcherCommand::Choose(w.tab(p));
    "commit the switch" => |w, _p| SwitcherCommand::Commit;
    "find" => |w, _p| FindCommand::Open;
    "type in the find bar" => |w, _p| FindCommand::SetQuery("bread".into());
    "close the find bar" => |w, _p| FindCommand::Close;
    "select" => |w, p| SidebarCommand::ToggleSelected(w.item(p));
    "select to" => |w, p| SidebarCommand::SelectTo(w.item(p));
    "rename" => |w, p| SidebarCommand::StartRenaming(Renaming::Item(w.item(p)));
    "hide the sidebar" => |w, _p| SidebarCommand::Toggle;
    "new window" => |w, _p| WindowCommand::New;
    "new private window" => |w, _p| WindowCommand::NewPrivate;
    "new mini window" => |w, _p| WindowCommand::NewMini;
    "close the window" => |w, _p| WindowCommand::Close;
    "full screen" => |w, _p| WindowCommand::ToggleFullscreen;
    "search the archive" => |w, _p| LibraryCommand::SearchArchive("site".into());
    "restore" => |w, p| LibraryCommand::Restore(archived(w, p));
    "forget an archived tab" => |w, p| LibraryCommand::RemoveArchived(archived(w, p));
    "clear the archive" => |w, _p| LibraryCommand::ClearArchive;
    "lift the protection" => |w, p| SiteCommand::SetProtection {
        host: host_of(&w.address(p)).unwrap_or_default(),
        on: p.1 % 2 == 0,
    };
    "type" => |w, p| CommandBarCommand::SetText(w.address(p));
    "submit" => |w, p| CommandBarCommand::Submit {
        index: None,
        disposition: DISPOSITIONS[p.1 % DISPOSITIONS.len()],
    };
    "answer yes" => |w, _p| Command::Confirm(true);
    "answer no" => |w, _p| Command::Confirm(false);
    "escape" => |w, _p| Command::Dismiss;
    "answer a page" => |w, p| answer(w, p);
}

fn action(pick: Pick) -> &'static str {
    let actions: Vec<_> = catalogue().map(|action| action.id).collect();
    pick.one_of(&actions).unwrap_or_default()
}

fn as_length(number: usize) -> f32 {
    u8::try_from(number).map_or(255.0, f32::from)
}

fn on_page(world: &World, pick: Pick, command: PageCommand) -> Command {
    Command::Page(world.page(pick), command)
}

fn destination(world: &World, pick: Pick) -> Destination {
    let index = pick.1 % 5;
    match pick.0 % 4 {
        0 => Destination::Favorites {
            profile: world.profile(pick.other()),
            index,
        },
        1 => Destination::Pinned {
            space: world.space(pick.other()),
            index,
        },
        2 => Destination::Folder {
            folder: world.folder(pick.other()),
            index,
        },
        _ => Destination::Today {
            space: world.space(pick.other()),
            index,
        },
    }
}

/// The button of the last message that offers to undo something.
fn undo(world: &World) -> ToastCommand {
    let toasts = world.window().map(|window| window.toasts.as_slice());
    let mut toasts = toasts.unwrap_or_default().iter().rev();
    let is_undo = |toast: &&Toast| matches!(toast.offer, Some((Offer::Undo, _)));
    ToastCommand::Act(toasts.find(is_undo).map_or(ToastId(0), |toast| toast.id))
}

fn archived(world: &World, pick: Pick) -> TabId {
    let archive = world.workspace().archive().iter();
    let tabs: Vec<_> = archive.map(|entry| entry.tab.id).collect();
    pick.one_of(&tabs).unwrap_or_else(|| world.tab(pick))
}

fn draft(world: &World, pick: Pick) -> SpaceCommand {
    let overlay = world.window().and_then(|window| window.overlay.as_ref());
    let Some(Overlay::SpaceEditor(draft)) = overlay else {
        return SpaceCommand::StartCreating;
    };
    let mut draft = draft.clone();
    draft.profile = world.profile(pick);
    draft.name = "Changed".into();
    SpaceCommand::Draft(draft)
}

fn answer(world: &World, pick: Pick) -> Command {
    let prompts: Vec<_> = world.state().prompts.iter().map(|it| it.id).collect();
    let answers = [
        Answer::Accept,
        Answer::AcceptAlways,
        Answer::Refuse,
        Answer::RefuseAlways,
    ];
    let answer = answers[pick.1 % answers.len()].clone();
    let prompt = pick.one_of(&prompts).unwrap_or(PromptId(999_999));
    Command::Prompt(PromptCommand { prompt, answer })
}
