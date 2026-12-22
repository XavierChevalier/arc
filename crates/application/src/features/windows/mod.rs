//! Windows: main, private and mini.

use solstice_domain::ids::WindowId;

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
    Focus(WindowId),
    Quit,
}

mod lifecycle;

pub(crate) use lifecycle::{open, restore};

use crate::core::Context;
use crate::effect::{Effect, WindowRequest};
use crate::event::WindowEvent;
use crate::state::WindowKind;

pub(crate) fn handle(ctx: &mut Context<'_>, command: WindowCommand) {
    let request = |request| Effect::Window(ctx.window, request);
    match command {
        WindowCommand::New => {
            open(ctx, WindowKind::Main);
        }
        WindowCommand::NewPrivate => {
            open(ctx, WindowKind::Private);
        }
        WindowCommand::NewMini => {
            open(ctx, WindowKind::Mini);
        }
        WindowCommand::Close => lifecycle::close(ctx, ctx.window),
        WindowCommand::Minimize => ctx.effect(request(WindowRequest::Minimize)),
        WindowCommand::ToggleMaximized => ctx.effect(request(WindowRequest::ToggleMaximized)),
        WindowCommand::ToggleFullscreen => {
            let fullscreen = ctx.window().is_some_and(|window| window.fullscreen);
            ctx.effect(request(WindowRequest::SetFullscreen(!fullscreen)));
        }
        WindowCommand::StartMoving => ctx.effect(request(WindowRequest::StartMoving)),
        WindowCommand::Focus(window) => ctx.effect(Effect::Window(window, WindowRequest::Focus)),
        WindowCommand::Quit => ctx.effect(Effect::Quit),
    }
}

pub(crate) fn on_event(ctx: &mut Context<'_>, fact: WindowEvent) {
    let id = ctx.window;
    let Some(window) = ctx.window_mut() else {
        return;
    };
    match fact {
        WindowEvent::Resized { size, scale } => {
            window.size = size;
            window.scale = scale;
        }
        WindowEvent::Focused(focused) => {
            window.focused = focused;
            if focused {
                ctx.state.focus_order.retain(|other| *other != id);
                ctx.state.focus_order.insert(0, id);
            }
        }
        WindowEvent::Placed(placement) => {
            window.fullscreen = placement.fullscreen;
            window.placement = Some(placement);
        }
        WindowEvent::CloseRequested => lifecycle::close(ctx, id),
        WindowEvent::PageFocused(_) => {}
    }
}

/// Closes what floats above the page, the last thing opened first.
pub(crate) fn dismiss(ctx: &mut Context<'_>) {
    let Some(window) = ctx.window_mut() else {
        return;
    };
    if window.page_menu.take().is_none() {
        window.overlay = None;
    }
}
