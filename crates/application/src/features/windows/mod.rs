//! Windows: main, private and mini.

mod choosing;
mod dismissing;
mod events;
mod leaving;
mod lifecycle;
mod settling;
mod succession;

pub(crate) use choosing::{enter, enter_kind, raise, stand_by};
pub(crate) use dismissing::dismiss;
pub(crate) use events::on_event;
pub(crate) use leaving::{Leaving, departure, give_up, go_on, object, stay};
pub(crate) use lifecycle::{open, restore};
pub(crate) use settling::Before;

use crate::core::Context;
use crate::effect::{Effect, KeyboardMove, WindowRequest};
use crate::features::command_bar::CommandBarCommand;
use crate::features::preview;
use crate::state::WindowKind;
use leaving::End;
use solstice_domain::ids::WindowId;
use solstice_domain::omnibox::CommandBarMode;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WindowCommand {
    New,
    NewPrivate,
    /// A mini window with the command bar open.
    NewMini,
    Close,
    Minimize,
    ToggleMaximized,
    ToggleFullscreen,
    /// The pointer is held on an empty part of the window: the system moves it.
    StartMoving,
    MoveKeyboard(KeyboardMove),
    Focus(WindowId),
    /// Asks first when files are still coming, or when pages would lose something.
    Quit,
    /// Even if files are still coming: the user was asked.
    QuitNow,
}

pub(crate) fn handle(ctx: &mut Context<'_>, command: WindowCommand) {
    match command {
        WindowCommand::New => open_asking(ctx, WindowKind::Main),
        WindowCommand::NewPrivate => open_asking(ctx, WindowKind::Private),
        WindowCommand::NewMini => preview::open_waiting(ctx),
        WindowCommand::Close => lifecycle::close(ctx, ctx.window),
        WindowCommand::Minimize => request(ctx, WindowRequest::Minimize),
        WindowCommand::ToggleMaximized => request(ctx, WindowRequest::ToggleMaximized),
        WindowCommand::ToggleFullscreen => {
            let fullscreen = ctx.window().is_some_and(|window| window.fullscreen);
            request(ctx, WindowRequest::SetFullscreen(!fullscreen));
        }
        WindowCommand::StartMoving => request(ctx, WindowRequest::StartMoving),
        WindowCommand::MoveKeyboard(way) => request(ctx, WindowRequest::MoveKeyboard(way)),
        WindowCommand::Focus(window) => {
            if ctx.state.windows.contains_key(&window) {
                ctx.window = window;
                raise(ctx);
            }
        }
        WindowCommand::Quit => lifecycle::quit(ctx),
        WindowCommand::QuitNow => leaving::leave(ctx, End::Browser, None),
    }
}

/// Opens a window and asks at once where to go: whoever wants a new window knows, and has the hands
/// on the keyboard.
fn open_asking(ctx: &mut Context<'_>, kind: WindowKind) {
    open(ctx, kind);
    ctx.run(CommandBarCommand::Open(CommandBarMode::NewTab));
}

fn request(ctx: &mut Context<'_>, request: WindowRequest) {
    if ctx.window().is_some() {
        ctx.effect(Effect::Window(ctx.window, request));
    }
}
