//! The name of the board and what concerns the whole of it.

use super::colours::{papers, swatch, swatches};
use super::keys::ZOOM_STEP;
use super::{Canvas, MARGIN, divider, floating};
use crate::Element;
use crate::view::View;
use solstice_application::features::boards::{BoardCommand, CanvasCommand, lettering};
use solstice_domain::canvas::{Edit, Viewport};
use solstice_domain::geometry::Point as Spot;
use solstice_ui::controls::{
    ButtonLook, MenuItem, button, icon_button, menu, popover, separator, with_icon,
};
use solstice_ui::prelude::*;

pub(super) fn view(view: &View<'_>, canvas: Canvas<'_>) -> Element {
    row()
        .key("header")
        .absolute()
        .top(MARGIN)
        .left(MARGIN)
        .right(MARGIN)
        .gap(8.0)
        .justify(Justify::SpaceBetween)
        .child(identity(view, canvas))
        .child(
            floating(view.tokens())
                .child(history(view, canvas))
                .child(divider(view.tokens()))
                .child(zoom(view, canvas)),
        )
}

fn identity(view: &View<'_>, canvas: Canvas<'_>) -> Element {
    let (tokens, words) = (view.tokens(), view.words);
    let colors = tokens.colors;
    let board = canvas.board;
    let name = canvas.session.board().name.clone();
    // Not a width of the design: that of the name, which a field does not take by itself.
    let width = lettering::room(&canvas.name(view), 14.0, None).width + 24.0;
    let name = text_field(name)
        .in_place()
        .placeholder(words.new_board())
        .on_submit(move |name| BoardCommand::Rename { board, name }.into())
        .hint_color(colors.text_muted)
        .selection_color(colors.accent.alpha(0.35))
        .caret_color(colors.accent)
        .element()
        .key("name")
        .label(words.board_name())
        .height(tokens.shapes.control_height)
        .width(width.clamp(96.0, 280.0))
        .shrink(1.0)
        .padding_x(8.0)
        .radius(tokens.shapes.control_radius)
        .align(Align::Center)
        .weight(600)
        .transition(motion::TOUCH)
        .when_hovered(|s| s.fill(colors.hover))
        .when_focused(|s| s.fill(colors.hover));
    floating(tokens)
        .shrink(1.0)
        .min_width(0.0)
        .child(name)
        .child(more(view, canvas))
}

/// The paper, and the board as a document.
fn more(view: &View<'_>, canvas: Canvas<'_>) -> Element {
    let (tokens, words) = (*view.tokens(), view.words);
    let (send, board) = (canvas.sender(), canvas.board);
    let current = canvas.session.board().background;
    icon_button(&tokens, "dots", words.about_board())
        .key("more")
        .popup(move || {
            let papers = papers(words);
            let holds = papers.iter().position(|(_, paper)| *paper == current);
            let papers = papers.into_iter().map(|(name, paper)| {
                let choose = send(CanvasCommand::Apply(Edit::Background(paper)));
                swatch(&tokens, name, Some(paper), paper == current, choose)
            });
            let act = |name, label, command: BoardCommand| {
                let button = button(&tokens, ButtonLook::Quiet, label);
                with_icon(&tokens, button, name)
                    .key(name)
                    .justify(Justify::Start)
                    .dismisses()
                    .on_click(command.into())
            };
            let delete = act("trash", words.delete_board(), BoardCommand::Delete(board));
            popover(&tokens)
                .padding(8.0)
                .gap(4.0)
                .child(
                    text(words.board_paper())
                        .font(11.0, 14.0)
                        .weight(600)
                        .color(tokens.colors.text_muted)
                        .padding_left(4.0),
                )
                .child(swatches(words.board_paper(), holds, papers))
                .child(separator(&tokens))
                .child(act(
                    "copy",
                    words.duplicate_board(),
                    BoardCommand::Duplicate(board),
                ))
                .child(delete.color(tokens.colors.danger))
        })
}

fn history(view: &View<'_>, canvas: Canvas<'_>) -> Element {
    let (tokens, words) = (view.tokens(), view.words);
    let undo = icon_button(tokens, "undo", words.undo())
        .key("undo")
        .disabled(!canvas.session.can_undo())
        .on_click(canvas.send(CanvasCommand::Undo));
    let redo = icon_button(tokens, "redo", words.redo())
        .key("redo")
        .disabled(!canvas.session.can_redo())
        .on_click(canvas.send(CanvasCommand::Redo));
    row().shrink(0.0).child(undo).child(redo)
}

fn zoom(view: &View<'_>, canvas: Canvas<'_>) -> Element {
    let (tokens, words) = (*view.tokens(), view.words);
    let zoom = canvas.session.viewport.zoom;
    let around = Spot::new(canvas.size.width / 2.0, canvas.size.height / 2.0);
    let by = move |factor: f32| CanvasCommand::Zoom { around, factor };
    let out = icon_button(&tokens, "zoom-out", words.board_zoom_out())
        .key("out")
        .disabled(zoom <= Viewport::MIN_ZOOM)
        .on_click(canvas.send(by(ZOOM_STEP.recip())));
    let closer = icon_button(&tokens, "zoom-in", words.board_zoom_in())
        .key("in")
        .disabled(zoom >= Viewport::MAX_ZOOM)
        .on_click(canvas.send(by(ZOOM_STEP)));
    let shown = words.percentage(&format!("{:.0}", zoom * 100.0));
    let send = canvas.sender();
    let level = button(&tokens, ButtonLook::Quiet, shown)
        .key("level")
        .tooltip(words.board_zoom())
        .width(56.0)
        .padding_x(0.0)
        .popup(move || {
            let levels = [0.5, 1.0, 2.0].map(|level: f32| {
                let label = words.percentage(&format!("{:.0}", level * 100.0));
                MenuItem::new(label, send(by(level / zoom)))
            });
            let all = MenuItem::new(words.show_whole_board(), send(CanvasCommand::ShowAll));
            menu(
                &tokens,
                [all, MenuItem::separator()].into_iter().chain(levels),
            )
        });
    row().shrink(0.0).child(out).child(level).child(closer)
}
