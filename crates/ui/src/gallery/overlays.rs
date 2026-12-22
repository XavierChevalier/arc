//! What floats over the rest.

use super::Story;
use crate::controls::{
    ButtonLook, MenuItem, Tokens, Tone, button, dialog, icon_button, menu, popover, select, toast,
    toasts,
};
use crate::element::{Element, column, row, text};
use crate::input::Key;
use crate::style::{LayoutStyle, TextStyle};

pub(super) fn stories() -> Vec<Story> {
    vec![
        Story::new("menu", 480.0, 300.0, menus).posed(|stage| {
            stage.click("More");
            stage.hover("Move to");
            stage.advance(400.0);
        }),
        Story::new("menu-keyboard", 480.0, 300.0, menus).posed(|stage| {
            stage.press_key(Key::Tab);
            stage.press_key(Key::Enter);
            stage.press_key(Key::ArrowDown);
        }),
        Story::new("select", 260.0, 80.0, selects),
        Story::new("select-open", 260.0, 220.0, selects).posed(|stage| stage.click("Search with")),
        Story::new("popover", 320.0, 200.0, popovers).posed(|stage| stage.click("Details")),
        Story::new("dialog", 520.0, 300.0, dialogs),
        Story::new("toasts", 480.0, 260.0, messages),
    ]
}

fn menus(tokens: &Tokens) -> Element<()> {
    let tokens = *tokens;
    let spaces = || {
        let names = ["Work", "Home", "Garden"];
        names
            .map(|name| MenuItem::new(name, ()).checked(name == "Home"))
            .into()
    };
    let items = move || {
        let items = [
            MenuItem::heading("Tab"),
            MenuItem::new("Copy link", ())
                .icon("link")
                .keys("Ctrl+Shift+C"),
            MenuItem::new("Duplicate", ()).icon("copy"),
            MenuItem::submenu("Move to", spaces).icon("folder"),
            MenuItem::separator(),
            MenuItem::new("Restore", ()).disabled(true),
            MenuItem::new("Close", ())
                .icon("close")
                .keys("Ctrl+W")
                .danger(),
        ];
        menu(&tokens, items)
    };
    icon_button(&tokens, "dots", "More").popup(items)
}

fn selects(tokens: &Tokens) -> Element<()> {
    let engines = ["Meadow", "Orchard", "Harbour"].map(|name| (name, ()));
    select(tokens, "Search with", engines, Some(1), "Pick one").width(200.0)
}

fn popovers(tokens: &Tokens) -> Element<()> {
    let tokens = *tokens;
    let content = move || {
        popover(&tokens)
            .width(240.0)
            .child(text("Connection").weight(600))
            .child(text(
                "What you send to this site cannot be read on the way.",
            ))
            .child(row().child(button(&tokens, ButtonLook::Plain, "Permissions").on_click(())))
    };
    button(&tokens, ButtonLook::Plain, "Details").popup(content)
}

fn dialogs(tokens: &Tokens) -> Element<()> {
    let words = "Its 12 tabs go to the archive, where they stay for 30 days.";
    let question = dialog(tokens, "Delete this space?", ())
        .body(text(words))
        .action(button(tokens, ButtonLook::Plain, "Keep it").on_click(()))
        .action(button(tokens, ButtonLook::Danger, "Delete space").on_click(()))
        .width(360.0);
    whole().child(text("What was there before")).child(question)
}

fn messages(tokens: &Tokens) -> Element<()> {
    let undo = button(tokens, ButtonLook::Quiet, "Undo").on_click(());
    let messages = [
        toast(tokens, Tone::Neutral, "Tab archived").child(undo),
        toast(tokens, Tone::Success, "Link copied"),
        toast(tokens, Tone::Info, "An update is ready"),
        toast(
            tokens,
            Tone::Danger,
            "No connection. Check the network, then try again.",
        ),
    ];
    whole().child(toasts(messages))
}

/// As large as the window, without the margins of the page.
fn whole() -> Element<()> {
    column().absolute().inset(0.0).padding(16.0)
}
