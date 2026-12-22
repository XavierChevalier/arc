//! Name, icon, colours and profile of a space. The window wears them while they are being chosen:
//! nothing covers it, and the panel stands next to the sidebar.

mod colors;
mod emoji;
mod icon;
mod light;
mod skies;
mod wheel;

use crate::Element;
use crate::stage::{frames, lettering};
use crate::view::View;
use solstice_application::Command;
use solstice_application::features::spaces::{SpaceCommand, SpaceDraft};
use solstice_application::features::windows::WindowCommand;
use solstice_domain::settings::SidebarSide;
use solstice_ui::controls::{ButtonLook, Tokens, button, panel, select, text_input};
use solstice_ui::prelude::*;
use std::borrow::Cow;

type Written = Cow<'static, str>;

const WIDTH: f32 = 372.0;
const PADDING: f32 = 16.0;
/// Between the panel and the edges of the card it floats over.
const INSET: f32 = 8.0;
/// Under the menus the panel may open.
const LAYER: i16 = 800;
/// Room for the names of the settings, on the left.
const LABELS: f32 = 104.0;

pub(crate) fn view(view: &View<'_>, draft: &SpaceDraft) -> Element {
    let editor = Editor {
        view,
        draft,
        tokens: view.look.on_panel(),
    };
    let words = view.words;
    let title = if draft.space.is_some() {
        words.space_editor_edit()
    } else {
        words.space_editor_new()
    };
    let left = view.state.settings.sidebar_side == SidebarSide::Left;
    let aside = if left { -INSET } else { INSET };
    let card = view.layout.card;
    let panel = panel(&editor.tokens)
        .key("space-editor")
        .role(Role::Dialog)
        .label(title.clone())
        .absolute()
        .top(INSET)
        .width(WIDTH.min(card.width - 2.0 * INSET))
        .max_height(card.height - 2.0 * INSET)
        .presence(
            Presence::fade()
                .scale(0.97)
                .slide(2.0 * aside, 0.0)
                .with_parent(),
            motion::PANELS,
        )
        .transform_origin(if left { 0.0 } else { 1.0 }, 0.0)
        .focus_trap()
        .on_escape(SpaceCommand::CancelDraft.into())
        .child(
            lettering::title(&editor.tokens, title)
                .heading(1)
                .padding_x(PADDING)
                .padding_top(PADDING)
                .padding_bottom(10.0),
        )
        .child(editor.body())
        .child(editor.actions());
    let panel = if left {
        panel.left(INSET)
    } else {
        panel.right(INSET)
    };
    // What is around waits for the editor to close, but the window can still be moved.
    let veil = row()
        .absolute()
        .inset(0.0)
        .on_press(WindowCommand::StartMoving.into());
    column()
        .key("space-ground")
        .absolute()
        .inset(0.0)
        .layer(LAYER)
        .exit(Presence::fade(), motion::FADE)
        .child(veil)
        .child(frames::placed(column().child(panel), card))
}

struct Editor<'a> {
    view: &'a View<'a>,
    draft: &'a SpaceDraft,
    tokens: Tokens,
}

impl Editor<'_> {
    /// The command that makes this change.
    fn with(&self, change: impl FnOnce(&mut SpaceDraft)) -> Command {
        changed(self.draft, change)
    }

    /// The commands of a control whose value is only known later.
    fn changing<T>(
        &self,
        change: impl Fn(&mut SpaceDraft, T) + 'static,
    ) -> impl Fn(T) -> Command + 'static {
        let draft = self.draft.clone();
        move |value| changed(&draft, |draft| change(draft, value))
    }

    fn body(&self) -> Element {
        column()
            .shrink(1.0)
            .min_height(0.0)
            .scroll_y()
            .padding_x(PADDING)
            // The ring of a field stays whole at the edge of what scrolls.
            .padding_y(2.0)
            .gap(18.0)
            .child(self.identity())
            .child(skies::view(self))
            .child(colors::view(self))
            .child(light::view(self))
            .child(self.profile())
    }

    fn identity(&self) -> Element {
        let words = self.view.words;
        let name = text_field(self.draft.name.clone())
            .placeholder(words.space_name_hint())
            .select_all_on_focus()
            .on_change(self.changing(|draft, name| draft.name = name))
            .on_submit(|_| SpaceCommand::SaveDraft.into());
        row().shrink(0.0).gap(10.0).child(icon::view(self)).child(
            text_input(&self.tokens, words.space_name(), name)
                .key("name")
                .fill_space()
                .height(36.0)
                .align(Align::Center)
                .autofocus(),
        )
    }

    /// Whose cookies and passwords the tabs of the space use.
    fn profile(&self) -> Element {
        let words = self.view.words;
        let profiles = self.view.state.workspace.profiles();
        let known = profiles
            .iter()
            .position(|profile| profile.id == self.draft.profile);
        let chosen = match self.draft.new_profile {
            Some(_) => Some(profiles.len()),
            None => known,
        };
        let choices = profiles.iter().map(|profile| {
            let choose = self.with(|draft| {
                draft.profile = profile.id;
                draft.new_profile = None;
            });
            (Written::from(profile.name.clone()), choose)
        });
        let create = self.with(|draft| {
            draft.new_profile.get_or_insert_default();
        });
        let choices = choices.chain([(words.space_new_profile(), create)]);
        let choice = select(&self.tokens, words.space_profile(), choices, chosen, "");
        column()
            .shrink(0.0)
            .gap(6.0)
            .child(self.setting(words.space_profile(), choice))
            .children(
                self.draft
                    .new_profile
                    .as_deref()
                    .map(|name| self.naming(name)),
            )
            .child(lettering::muted(&self.tokens, words.space_profile_note()).font(12.0, 16.0))
    }

    /// The name of the profile that will come with the space.
    fn naming(&self, name: &str) -> Element {
        let words = self.view.words;
        let name = text_field(name.to_owned())
            .placeholder(words.space_new_profile_hint())
            .on_change(self.changing(|draft, name| draft.new_profile = Some(name)))
            .on_submit(|_| SpaceCommand::SaveDraft.into());
        let field = text_input(&self.tokens, words.space_new_profile_name(), name);
        self.setting(
            words.space_new_profile_name(),
            field.key("profile").autofocus(),
        )
    }

    fn actions(&self) -> Element {
        let words = self.view.words;
        let save = if self.draft.space.is_some() {
            words.editor_save()
        } else {
            words.space_create()
        };
        let cancel = button(&self.tokens, ButtonLook::Plain, words.editor_cancel())
            .on_click(SpaceCommand::CancelDraft.into());
        // A space without a name could not be told from the others.
        let save = button(&self.tokens, ButtonLook::Primary, save)
            .disabled(self.draft.name.trim().is_empty())
            .on_click(SpaceCommand::SaveDraft.into());
        row()
            .shrink(0.0)
            .gap(8.0)
            .justify(Justify::End)
            .padding(PADDING)
            .child(cancel)
            .child(save)
    }

    /// A name on the left, a control on the right.
    fn setting(&self, name: Written, control: Element) -> Element {
        row()
            .shrink(0.0)
            .gap(8.0)
            .child(
                lettering::body(&self.tokens, name)
                    .width(LABELS)
                    .shrink(0.0)
                    .truncate()
                    .decorative(),
            )
            .child(control.fill_space().min_width(0.0))
    }

    fn section(&self, name: Written) -> Element {
        column()
            .shrink(0.0)
            .gap(8.0)
            .child(lettering::label(&self.tokens, name).heading(2))
    }
}

fn changed(draft: &SpaceDraft, change: impl FnOnce(&mut SpaceDraft)) -> Command {
    let mut draft = draft.clone();
    change(&mut draft);
    SpaceCommand::Draft(Box::new(draft)).into()
}
