//! What the system reports about windows.

use super::lifecycle;
use crate::core::Context;
use crate::event::WindowEvent;
use crate::features::{browsing, splits};
use crate::ports::system::WindowPlacement;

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
        WindowEvent::Covered(covered) => window.covered = covered,
        WindowEvent::Placed(placement) => placed(ctx, placement),
        WindowEvent::CloseRequested => lifecycle::close(ctx, id),
        WindowEvent::PageFocused(tab) => {
            if let Some(tab) = tab {
                splits::focus(ctx, tab);
            }
        }
    }
}

fn placed(ctx: &mut Context<'_>, placement: WindowPlacement) {
    let id = ctx.window;
    let Some(window) = ctx.window_mut() else {
        return;
    };
    let was_fullscreen = std::mem::replace(&mut window.fullscreen, placement.fullscreen);
    window.placement = Some(placement);
    if was_fullscreen && !placement.fullscreen {
        // The system took the window back: what covers it would be cut out of place.
        window.fullscreen_for_page = false;
        browsing::leave_fullscreen(ctx, id);
    }
}
