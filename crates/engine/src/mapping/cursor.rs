use cef::CursorType;
use solstice_application::ports::engine::Cursor;

pub(crate) fn cursor(shape: CursorType) -> Cursor {
    match shape {
        CursorType::HAND | CursorType::ALIAS => Cursor::Pointer,
        CursorType::IBEAM | CursorType::VERTICALTEXT => Cursor::Text,
        CursorType::MOVE
        | CursorType::MIDDLEPANNING
        | CursorType::MIDDLE_PANNING_VERTICAL
        | CursorType::MIDDLE_PANNING_HORIZONTAL => Cursor::Move,
        CursorType::GRAB => Cursor::Grab,
        CursorType::GRABBING | CursorType::DND_MOVE | CursorType::DND_COPY => Cursor::Grabbing,
        CursorType::NOTALLOWED | CursorType::NODROP | CursorType::DND_NONE => Cursor::NotAllowed,
        CursorType::CROSS | CursorType::CELL => Cursor::Crosshair,
        CursorType::WAIT => Cursor::Wait,
        CursorType::PROGRESS => Cursor::Progress,
        CursorType::HELP => Cursor::Help,
        CursorType::EASTRESIZE
        | CursorType::WESTRESIZE
        | CursorType::EASTWESTRESIZE
        | CursorType::COLUMNRESIZE => Cursor::ResizeHorizontal,
        CursorType::NORTHRESIZE
        | CursorType::SOUTHRESIZE
        | CursorType::NORTHSOUTHRESIZE
        | CursorType::ROWRESIZE => Cursor::ResizeVertical,
        CursorType::NORTHWESTRESIZE
        | CursorType::SOUTHEASTRESIZE
        | CursorType::NORTHWESTSOUTHEASTRESIZE => Cursor::ResizeDiagonalDown,
        CursorType::NORTHEASTRESIZE
        | CursorType::SOUTHWESTRESIZE
        | CursorType::NORTHEASTSOUTHWESTRESIZE => Cursor::ResizeDiagonalUp,
        CursorType::ZOOMIN => Cursor::ZoomIn,
        CursorType::ZOOMOUT => Cursor::ZoomOut,
        CursorType::NONE => Cursor::Hidden,
        // Pictures supplied by pages could imitate our interface or hide the pointer: they are
        // shown as the default pointer, like everything we do not know.
        _ => Cursor::Default,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_and_text_get_their_usual_pointers() {
        assert_eq!(cursor(CursorType::HAND), Cursor::Pointer);
        assert_eq!(cursor(CursorType::IBEAM), Cursor::Text);
        assert_eq!(cursor(CursorType::POINTER), Cursor::Default);
    }

    #[test]
    fn opposite_edges_share_one_resize_pointer() {
        for (one, other, expected) in [
            (
                CursorType::EASTRESIZE,
                CursorType::WESTRESIZE,
                Cursor::ResizeHorizontal,
            ),
            (
                CursorType::NORTHRESIZE,
                CursorType::SOUTHRESIZE,
                Cursor::ResizeVertical,
            ),
            (
                CursorType::NORTHWESTRESIZE,
                CursorType::SOUTHEASTRESIZE,
                Cursor::ResizeDiagonalDown,
            ),
            (
                CursorType::NORTHEASTRESIZE,
                CursorType::SOUTHWESTRESIZE,
                Cursor::ResizeDiagonalUp,
            ),
        ] {
            assert_eq!(cursor(one), expected);
            assert_eq!(cursor(other), expected);
        }
    }

    #[test]
    fn a_picture_supplied_by_a_page_is_not_used_as_a_pointer() {
        assert_eq!(cursor(CursorType::CUSTOM), Cursor::Default);
    }
}
