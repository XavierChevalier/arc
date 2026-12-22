//! The buttons that a window has when the system draws none: on Linux.

use crate::Element;
use crate::view::View;
use solstice_application::features::windows::WindowCommand;
use solstice_domain::layout::WINDOW_MARGIN;
use solstice_domain::settings::SidebarSide;
use solstice_domain::shortcuts::Platform;
use solstice_ui::prelude::*;

/// Width of one button.
const SIDE: f32 = 24.0;
/// Room for the buttons that macOS draws by itself, next to the edge of the sidebar.
const TRAFFIC_LIGHTS: f32 = 62.0;

/// The buttons, or the room that the system needs for its own. `None` when there is nothing to
/// leave room for.
pub(crate) fn window_controls(view: &View<'_>) -> Option<Element> {
    if view.window.fullscreen {
        return None;
    }
    match view.state.environment.platform {
        Platform::Linux => Some(buttons(view)),
        Platform::MacOs => {
            let covered = view.state.settings.sidebar_side == SidebarSide::Left;
            covered.then(|| {
                row()
                    .key("system-controls")
                    .width(TRAFFIC_LIGHTS)
                    .shrink(0.0)
            })
        }
    }
}

/// A mini window has no sidebar to hold its buttons: they take the end of its toolbar.
pub(super) fn of_mini_window(view: &View<'_>) -> Element {
    let bar = view.layout.toolbar.unwrap_or(view.layout.card);
    let controls = window_controls(view);
    let controls = controls.filter(|_| view.state.environment.platform == Platform::Linux);
    column()
        .key("mini-controls")
        .absolute()
        .top(bar.y)
        .right(WINDOW_MARGIN)
        .height(solstice_domain::layout::TOOLBAR_HEIGHT)
        .justify(Justify::Center)
        .children(controls)
}

fn buttons(view: &View<'_>) -> Element {
    let words = view.words;
    let maximized = view.window.placement.is_some_and(|place| place.maximized);
    let (icon, label) = if maximized {
        ("restore", words.sidebar_window_restore())
    } else {
        ("window-maximize", words.sidebar_window_maximize())
    };
    let colors = view.tokens().colors;
    let close = button(view, "close", words.sidebar_window_close())
        .on_click(WindowCommand::Close.into())
        .when_hovered(|s| s.fill(colors.danger).color(colors.panel).opacity(1.0));
    row()
        .key("window-controls")
        .shrink(0.0)
        .role(Role::Group)
        .hover_group()
        .child(
            button(view, "window-minimize", words.sidebar_window_minimize())
                .on_click(WindowCommand::Minimize.into()),
        )
        .child(button(view, icon, label).on_click(WindowCommand::ToggleMaximized.into()))
        .child(close)
}

/// Discs, like the pebbles of the favourites, that stay quiet until the pointer comes.
fn button(view: &View<'_>, name: &'static str, label: std::borrow::Cow<'static, str>) -> Element {
    let colors = view.tokens().colors;
    row()
        .key(name)
        .square(SIDE)
        .shrink(0.0)
        .centered()
        .radius(SIDE / 2.0)
        .role(Role::Button)
        .label(label.clone())
        .tooltip(label)
        .color(colors.text_muted)
        .opacity(0.72)
        .transition(motion::TOUCH)
        .when_group_hovered(|s| s.opacity(1.0))
        .when_hovered(|s| s.fill(colors.hover).color(colors.text))
        .when_pressed(|s| s.scale(0.92))
        .when_focus_visible(|s| s.border(2.0, colors.accent).opacity(1.0))
        .child(icon(name).square(14.0).decorative())
}
