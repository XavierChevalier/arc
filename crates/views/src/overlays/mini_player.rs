//! The video of a tab in a corner of the window, while its page is out of sight.

use crate::Element;
use crate::prompts::page_text;
use crate::stage::{frames, lettering, names};
use crate::view::View;
use solstice_application::Command;
use solstice_application::features::browsing::PageCommand;
use solstice_application::features::media::{MiniPlayer, MiniPlayerCommand};
use solstice_domain::geometry::Rect as Area;
use solstice_domain::ids::TabId;
use solstice_domain::layout::{Corner, MINI_PLAYER_MAX, MINI_PLAYER_MIN};
use solstice_ui::Lift;
use solstice_ui::controls::{icon_button, panel};
use solstice_ui::motion;
use solstice_ui::prelude::*;

const RADIUS: f32 = 14.0;
const GRIP: f32 = 22.0;
/// What an arrow key adds to the width.
const STEP: f32 = 20.0;
/// Letters of what plays, which the page writes as it likes.
const LETTERS: usize = 120;

/// What the pointer carries while the player is moved. Nothing takes it: it is let go.
#[derive(Clone)]
struct Player;

pub(crate) fn view(view: &View<'_>) -> Option<Element> {
    let player = view.state.mini_player.as_ref()?;
    if player.window != view.window.id {
        return None;
    }
    let area = view.state.mini_player_rect()?;
    let colors = view.tokens().colors;
    let title = title(view, player.tab);
    let video = picture(TextureId::Page(player.tab.0));
    let frame = column()
        .key(("mini-player", player.tab.0))
        .role(Role::Group)
        .label(view.words.player_named(&title))
        .hover_group()
        .radius(RADIUS)
        .clip()
        .fill(colors.shadow.alpha(1.0))
        .shadow(Shadow {
            color: colors.shadow,
            blur: 28.0,
            spread: 0.0,
            offset: [0.0, 10.0],
        })
        .cursor(Cursor::Grab)
        .draggable(Player)
        .lift(Lift::default())
        .when_dragged(|s| s.opacity(0.0))
        .on_let_go(|thrown| {
            let Point { x, y } = thrown.velocity;
            let velocity = solstice_domain::geometry::Point::new(x, y);
            let player = frames::rect(thrown.bounds);
            MiniPlayerCommand::Drop { player, velocity }.into()
        })
        .on_double_click(MiniPlayerCommand::Return.into())
        .transition_of(
            [Property::Inset, Property::Width, Property::Height],
            motion::PANELS,
        )
        .presence(Presence::fade().scale(0.85), motion::PANELS)
        .child(video.absolute().inset(0.0).decorative())
        .child(controls(view, player, title))
        .child(grip(view, player, area));
    Some(frames::placed(frame, area))
}

/// What plays, when the page tells: its title often says more about the site.
fn title(view: &View<'_>, tab: TabId) -> String {
    let page = view.state.page(tab);
    let told = page.and_then(|page| page.page.media.as_ref()?.label());
    let told = told.map(|label| page_text::plain_line(&label, LETTERS));
    told.unwrap_or_else(|| names::title_of(view, tab))
}

fn controls(view: &View<'_>, player: &MiniPlayer, title: String) -> Element {
    let words = view.words;
    let tokens = view.tokens();
    let media = view
        .state
        .page(player.tab)
        .and_then(|page| page.page.media.as_ref());
    let playing = media.is_some_and(|media| media.playing);
    let (icon, label) = if playing {
        ("pause", words.player_pause())
    } else {
        ("play", words.player_play())
    };
    let toggle = Command::Page(player.tab, PageCommand::TogglePlayback);
    let control =
        |icon, label, command: Command| icon_button(tokens, icon, label).on_click(command);
    let title = lettering::body(tokens, title).truncate();
    panel(tokens)
        .role(Role::Toolbar)
        .direction(Direction::Row)
        .align(Align::Center)
        .absolute()
        .left(8.0)
        .right(8.0)
        .bottom(8.0)
        .height(38.0)
        .padding(4.0)
        .gap(2.0)
        .radius(11.0)
        .transition(motion::TOUCH)
        .opacity(0.0)
        .offset(0.0, 6.0)
        .when_group_hovered(|s| s.opacity(1.0).offset(0.0, 0.0))
        .child(control(icon, label, toggle))
        .child(title.fill_space().padding_x(4.0).decorative())
        .child(control(
            "arrow",
            words.player_return(),
            MiniPlayerCommand::Return.into(),
        ))
        .child(control(
            "close",
            words.player_close(),
            MiniPlayerCommand::Close.into(),
        ))
}

/// In the corner that looks at the middle of the window: the opposite one does not move.
fn grip(view: &View<'_>, player: &MiniPlayer, area: Area) -> Element {
    let is_left = matches!(player.corner, Corner::TopLeft | Corner::BottomLeft);
    let is_top = matches!(player.corner, Corner::TopLeft | Corner::TopRight);
    let resized = |width: f32| {
        let width = width.clamp(MINI_PLAYER_MIN.width, MINI_PLAYER_MAX.width);
        Command::from(MiniPlayerCommand::Resize(width))
    };
    let (wide, narrow) = if is_left {
        (Key::ArrowRight, Key::ArrowLeft)
    } else {
        (Key::ArrowLeft, Key::ArrowRight)
    };
    let in_corner = |element: Element| {
        let element = if is_left {
            element.right(0.0)
        } else {
            element.left(0.0)
        };
        if is_top {
            element.bottom(0.0)
        } else {
            element.top(0.0)
        }
    };
    // Only the corner of this frame shows: a bracket that follows the edge of the player.
    let bracket = row()
        .absolute()
        .square(3.0 * GRIP)
        .radius(RADIUS)
        .border(3.0, view.tokens().colors.accent)
        .transition(motion::TOUCH)
        .opacity(0.0)
        .when_group_hovered(|s| s.opacity(1.0));
    let grip = row()
        .role(Role::Slider)
        .label(view.words.player_resize())
        .amount(area.width, MINI_PLAYER_MIN.width..=MINI_PLAYER_MAX.width)
        .focusable()
        .absolute()
        .square(GRIP)
        .cursor(if is_left == is_top {
            Cursor::ResizeDiagonalDown
        } else {
            Cursor::ResizeDiagonalUp
        })
        .on_drag(move |drag| {
            // The pointer holds the middle of the grip, not the very corner.
            let held = GRIP / 2.0 + drag.position.x;
            resized(if is_left {
                held - area.x
            } else {
                area.right() + GRIP - held
            })
        })
        .on_key(wide, resized(area.width + STEP))
        .on_key(narrow, resized(area.width - STEP))
        .clip()
        .child(in_corner(bracket));
    in_corner(grip)
}
