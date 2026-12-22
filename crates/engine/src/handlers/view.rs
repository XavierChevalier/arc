use super::access::Narrator;
use crate::engine::drag::Drag;
use crate::engine::sink::deliver;
use crate::locks::lock;
use crate::page::Page;
use crate::strings::int;
use cef::{
    AccessibilityHandler, Browser, DragData, DragOperationsMask, FocusHandler, FocusSource,
    ImplDragData, ImplFocusHandler, ImplRenderHandler, PaintElementType, Range, Rect,
    RenderHandler, ScreenInfo, WrapFocusHandler, WrapRenderHandler, rc::Rc, wrap_focus_handler,
    wrap_render_handler,
};
use solstice_application::ports::engine::{EngineEvent, FrameLayer, PageFrame};
use solstice_domain::geometry as logical;
use std::os::raw::c_int;
use std::sync::Arc;

const BYTES_PER_PIXEL: usize = 4;

wrap_render_handler! {
    // The screen Chromium believes it paints on.
    pub(crate) struct Screen {
        page: Arc<Page>,
    }

    impl RenderHandler {
        fn view_rect(&self, _browser: Option<&mut Browser>, rect: Option<&mut Rect>) {
            if let Some(rect) = rect {
                *rect = lock(&self.page.view).area();
            }
        }

        fn screen_point(
            &self,
            _browser: Option<&mut Browser>,
            view_x: c_int,
            view_y: c_int,
            screen_x: Option<&mut c_int>,
            screen_y: Option<&mut c_int>,
        ) -> c_int {
            // Pages do not learn where the window is: it would help to recognise the user.
            if let (Some(x), Some(y)) = (screen_x, screen_y) {
                (*x, *y) = (view_x, view_y);
            }
            1
        }

        fn screen_info(
            &self,
            _browser: Option<&mut Browser>,
            screen_info: Option<&mut ScreenInfo>,
        ) -> c_int {
            let Some(info) = screen_info else { return 0 };
            let view = lock(&self.page.view);
            info.device_scale_factor = view.scale;
            info.depth = 24;
            info.depth_per_component = 8;
            info.rect = view.area();
            info.available_rect = view.area();
            1
        }

        fn accessibility_handler(&self) -> Option<AccessibilityHandler> {
            Some(Narrator::new(self.page.clone()))
        }

        fn on_popup_show(&self, _browser: Option<&mut Browser>, show: c_int) {
            if show == 0 {
                lock(&self.page.view).popup = None;
                self.page.close_popup_layer();
            }
        }

        fn on_popup_size(&self, _browser: Option<&mut Browser>, rect: Option<&Rect>) {
            if let Some(rect) = rect {
                lock(&self.page.view).popup = Some(logical_rect(rect));
            }
        }

        fn on_paint(
            &self,
            _browser: Option<&mut Browser>,
            type_: PaintElementType,
            dirty_rects: Option<&[Rect]>,
            buffer: *const u8,
            width: c_int,
            height: c_int,
        ) {
            let (Ok(width), Ok(height)) = (u32::try_from(width), u32::try_from(height)) else {
                return;
            };
            if buffer.is_null() || width == 0 || height == 0 || self.page.is_getting_ready() {
                return;
            }
            if lock(&self.page.view).is_posing() {
                return;
            }
            let length = width as usize * height as usize * BYTES_PER_PIXEL;
            #[expect(unsafe_code, reason = "the picture comes as a bare pointer")]
            // SAFETY: Chromium guarantees `width * height` pixels of four bytes, valid and left
            // untouched until this call returns. The slice does not outlive it.
            let pixels = unsafe { std::slice::from_raw_parts(buffer, length) };
            let damage: Vec<[u32; 4]> =
                dirty_rects.unwrap_or_default().iter().filter_map(area).collect();
            self.page.painted(type_ == PaintElementType::POPUP, width, height, pixels, &damage);
        }

        /// Dragging stays inside of the page: we play the part of the system.
        fn start_dragging(
            &self,
            _browser: Option<&mut Browser>,
            drag_data: Option<&mut DragData>,
            allowed_ops: DragOperationsMask,
            _x: c_int,
            _y: c_int,
        ) -> c_int {
            // Files from the page cannot be read back by it, but links and text can.
            let Some(data) = drag_data.and_then(|data| ImplDragData::clone(data)) else { return 0 };
            data.reset_file_contents();
            *lock(&self.page.drag) = Some(Drag::of_page(data, allowed_ops));
            self.page.shared.outbox.request_collection();
            1
        }

        fn update_drag_cursor(
            &self,
            _browser: Option<&mut Browser>,
            operation: DragOperationsMask,
        ) {
            let cursor =
                lock(&self.page.drag).as_mut().and_then(|drag| drag.offer(operation));
            if let Some(cursor) = cursor {
                lock(&self.page.view).cursor = cursor;
            }
        }

        fn on_ime_composition_range_changed(
            &self,
            _browser: Option<&mut Browser>,
            _selected_range: Option<&Range>,
            character_bounds: Option<&[Rect]>,
        ) {
            let last = character_bounds.and_then(<[Rect]>::last).map(logical_rect);
            lock(&self.page.view).composition = last;
        }
    }
}

wrap_focus_handler! {
    pub(crate) struct Focus {
        page: Arc<Page>,
    }

    impl FocusHandler {
        /// Returning 1 refuses the focus: a page that loads in the background must not take it.
        fn on_set_focus(&self, _browser: Option<&mut Browser>, _source: FocusSource) -> c_int {
            int(!lock(&self.page.view).focused)
        }

        fn on_take_focus(&self, _browser: Option<&mut Browser>, next: c_int) {
            let backwards = next == 0;
            self.page.report(move |tab| EngineEvent::KeyboardReleased { tab, backwards });
        }
    }
}

impl Page {
    fn painted(&self, popup: bool, width: u32, height: u32, pixels: &[u8], damage: &[[u32; 4]]) {
        let layer = if popup {
            let area = lock(&self.view).popup;
            // A picture without a place cannot be shown.
            if area.is_none() {
                return;
            }
            FrameLayer::Popup(area)
        } else {
            FrameLayer::View
        };
        let delivered = self.tab().is_some_and(|tab| {
            deliver(PageFrame {
                tab,
                layer,
                width,
                height,
                pixels,
                damage,
            })
        });
        if !delivered {
            lock(&self.view).repaint = true;
            self.shared.outbox.request_collection();
        }
    }

    fn close_popup_layer(&self) {
        let layer = FrameLayer::Popup(None);
        if let Some(tab) = self.tab() {
            deliver(PageFrame {
                tab,
                layer,
                width: 0,
                height: 0,
                pixels: &[],
                damage: &[],
            });
        }
    }
}

fn logical_rect(rect: &Rect) -> logical::Rect {
    logical::Rect::new(
        rect.x as f32,
        rect.y as f32,
        rect.width as f32,
        rect.height as f32,
    )
}

fn area(rect: &Rect) -> Option<[u32; 4]> {
    let side = |length: c_int| u32::try_from(length).ok();
    Some([
        side(rect.x)?,
        side(rect.y)?,
        side(rect.width)?,
        side(rect.height)?,
    ])
}
