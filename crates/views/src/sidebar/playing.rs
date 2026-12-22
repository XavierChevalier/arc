//! What plays somewhere the user is not looking.

use super::face::Face;
use super::kit::Kit;
use super::list::sound;
use super::parts::small_button;
use crate::Element;
use crate::view::View;
use solstice_application::Command;
use solstice_application::features::browsing::PageCommand;
use solstice_application::features::media::MiniPlayerCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_domain::page::MediaState;
use solstice_ui::prelude::*;

/// More would push the tabs out of the sidebar.
const AT_MOST: usize = 3;

pub(super) fn view(view: &View<'_>, kit: &Kit) -> Option<Element> {
    let shown = view.state.active_panes(view.window);
    let playing = view.state.pages.iter().filter_map(|(tab, live)| {
        let media = live.page.media.as_ref()?;
        // `None` for the tabs of another kind of window: what is private stays there.
        let face = Face::of(view, &shown, *tab).filter(|face| !face.shown)?;
        Some((face, media))
    });
    let mut playing: Vec<_> = playing.collect();
    // What is heard comes before what waits.
    playing.sort_by_key(|(_, media)| !media.playing);
    let cards = playing.into_iter().take(AT_MOST);
    let cards: Vec<_> = cards.map(|(face, media)| card(kit, &face, media)).collect();
    (!cards.is_empty()).then(|| {
        column()
            .key("playing")
            .shrink(0.0)
            .gap(4.0)
            .role(Role::Group)
            .label(kit.words.sidebar_now_playing())
            .presence(Presence::fade().collapse(), motion::ROWS)
            .children(cards)
    })
}

fn card(kit: &Kit, face: &Face, media: &MediaState) -> Element {
    let (colors, words, tab) = (kit.tokens.colors, kit.words, face.tab);
    let (icon, label) = if media.playing {
        ("pause", words.sidebar_pause())
    } else {
        ("play", words.sidebar_play())
    };
    let title = media.label().unwrap_or_else(|| face.title.clone());
    let player = media.has_video.then(|| {
        small_button(&kit.tokens, "mini-window", words.sidebar_show_player())
            .key("player")
            .on_click(MiniPlayerCommand::Show(tab).into())
    });
    row()
        .key(("playing", tab.0))
        .height(38.0)
        .shrink(0.0)
        .padding_left(10.0)
        .padding_right(8.0)
        .gap(8.0)
        .radius(12.0)
        .fill(colors.surface)
        .role(Role::Button)
        .label(words.sidebar_go_to_tab(&title))
        .tooltip(title.clone())
        .transition(motion::TOUCH)
        .glide(motion::ROWS)
        .presence(Presence::fade().collapse(), motion::ROWS)
        .when_hovered(|s| s.fill(colors.hover))
        .when_focus_visible(|s| s.border(2.0, colors.accent))
        .on_click(TabCommand::Activate(face.item()).into())
        .child(face.picture(&kit.tokens, 18.0))
        .child(text(title).font(12.0, 16.0).truncate().fill_space())
        .child(
            row()
                .shrink(0.0)
                .child(
                    small_button(&kit.tokens, icon, label)
                        .key("toggle")
                        .color(colors.text)
                        .on_click(Command::Page(tab, PageCommand::TogglePlayback)),
                )
                .children(sound(kit, face))
                .children(player),
        )
}
