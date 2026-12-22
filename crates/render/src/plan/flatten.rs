//! Decides whether a translucent layer must be drawn aside first.
//!
//! Drawing aside costs a texture and two passes. When nothing overlaps inside the layer, giving
//! its opacity to each command is the same picture for free.

use solstice_ui::scene::{Command, Rect};

/// Comparing every pair is only worth it for a handful of commands.
const MAX_COMPARED: usize = 12;

pub(crate) fn needs_flattening(content: &[Command]) -> bool {
    let is_scope = |command: &&Command| matches!(command, Command::Push(_) | Command::Pop);
    let nested = content.iter().any(|command| is_scope(&command));
    let drawn = || content.iter().filter(|command| !is_scope(command));
    if drawn().nth(1).is_none() {
        return false;
    }
    if nested || drawn().nth(MAX_COMPARED).is_some() {
        return true;
    }
    let extents: Option<Vec<Rect>> = drawn().map(extent).collect();
    extents.is_none_or(|extents| overlapping(&extents))
}

fn overlapping(extents: &[Rect]) -> bool {
    extents.iter().enumerate().any(|(index, extent)| {
        extents[index + 1..].iter().any(|other| {
            let shared = extent.intersect(other);
            shared.width > 0.0 && shared.height > 0.0
        })
    })
}

/// What a command may paint. `None` when only the glyphs or the background would tell.
fn extent(command: &Command) -> Option<Rect> {
    match command {
        Command::Quad(quad) => Some(quad.shadow.map_or(quad.rect, |shadow| {
            let around = quad
                .rect
                .inset(-(shadow.spread.max(0.0) + 1.5 * shadow.blur));
            let left = around.x + shadow.offset[0].min(0.0);
            let top = around.y + shadow.offset[1].min(0.0);
            let width = around.width + shadow.offset[0].abs();
            Rect::new(left, top, width, around.height + shadow.offset[1].abs())
        })),
        Command::Icon(icon) => Some(icon.rect),
        Command::Picture(picture) => Some(picture.rect),
        Command::Grain { rect, .. } => Some(*rect),
        Command::Text(_)
        | Command::Stroke(_)
        | Command::Backdrop { .. }
        | Command::Push(_)
        | Command::Pop => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use solstice_ui::scene::{Color, Corners, Icon, Layer, Quad, Shadow};

    fn quad(x: f32, shadow: Option<Shadow>) -> Command {
        Command::Quad(Quad {
            rect: Rect::new(x, 0.0, 10.0, 10.0),
            corners: Corners::default(),
            fill: Color::WHITE.into(),
            border: None,
            shadow,
        })
    }

    fn icon(x: f32) -> Command {
        Command::Icon(Icon {
            name: "plus",
            rect: Rect::new(x, 0.0, 10.0, 10.0),
            color: Color::BLACK,
        })
    }

    #[test]
    fn a_lone_command_takes_the_opacity_itself() {
        assert!(!needs_flattening(&[quad(0.0, None)]));
        let wrapped = [Command::Push(Layer::default()), icon(0.0), Command::Pop];
        assert!(!needs_flattening(&wrapped));
    }

    #[test]
    fn neighbours_that_do_not_touch_stay_apart() {
        assert!(!needs_flattening(&[quad(0.0, None), icon(10.0)]));
    }

    #[test]
    fn an_icon_on_a_background_must_be_flattened() {
        assert!(needs_flattening(&[quad(0.0, None), icon(2.0)]));
    }

    #[test]
    fn a_shadow_reaching_the_neighbour_counts_as_overlap() {
        let shadow = Shadow {
            color: Color::BLACK,
            blur: 8.0,
            spread: 0.0,
            offset: [0.0; 2],
        };
        assert!(needs_flattening(&[quad(0.0, Some(shadow)), icon(15.0)]));
    }
}
