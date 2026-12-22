//! Documents that come from us rather than from the network.

use crate::strings::int;
use cef::{
    Callback, CefString, ImplResourceHandler, ImplResponse, Request, ResourceHandler,
    ResourceReadCallback, Response, WrapResourceHandler, rc::Rc, wrap_resource_handler,
};
use std::os::raw::c_int;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The document keeps its site, which it needs to load what it refers to, and loses everything
/// else: scripts, forms, windows, dialogs.
const POLICY: &str = "sandbox allow-same-origin";

pub(super) fn serve(content: Arc<[u8]>) -> ResourceHandler {
    Content::new(content, Arc::default())
}

wrap_resource_handler! {
    struct Content {
        bytes: Arc<[u8]>,
        read: Arc<AtomicUsize>,
    }

    impl ResourceHandler {
        fn open(
            &self,
            _request: Option<&mut Request>,
            handle_request: Option<&mut c_int>,
            _callback: Option<&mut Callback>,
        ) -> c_int {
            if let Some(at_once) = handle_request {
                *at_once = 1;
            }
            1
        }

        fn response_headers(
            &self,
            response: Option<&mut Response>,
            response_length: Option<&mut i64>,
            _redirect_url: Option<&mut CefString>,
        ) {
            if let Some(response) = response {
                response.set_status(200);
                response.set_mime_type(Some(&"text/html".into()));
                response.set_charset(Some(&"utf-8".into()));
                response.set_header_by_name(
                    Some(&"Content-Security-Policy".into()),
                    Some(&POLICY.into()),
                    1,
                );
            }
            if let Some(length) = response_length {
                *length = i64::try_from(self.bytes.len()).unwrap_or(-1);
            }
        }

        fn read(
            &self,
            data_out: *mut u8,
            bytes_to_read: c_int,
            bytes_read: Option<&mut c_int>,
            _callback: Option<&mut ResourceReadCallback>,
        ) -> c_int {
            let start = self.read.load(Ordering::Relaxed);
            let rest = self.bytes.get(start..).unwrap_or_default();
            let count = rest.len().min(usize::try_from(bytes_to_read).unwrap_or(0));
            if !data_out.is_null() {
                #[expect(unsafe_code, reason = "the buffer comes as a bare pointer")]
                // SAFETY: Chromium gives a buffer of `bytes_to_read` bytes, of which at most
                // `count` are written, and `rest` holds at least `count`.
                unsafe { std::ptr::copy_nonoverlapping(rest.as_ptr(), data_out, count) };
            }
            self.read.store(start + count, Ordering::Relaxed);
            if let Some(read) = bytes_read {
                *read = c_int::try_from(count).unwrap_or(0);
            }
            int(count > 0)
        }
    }
}
