//! Chromium writes the names of files in the encoding of the locale, and aborts the program when it
//! meets one that does not fit: `été.txt` is enough where the locale is missing, or is `C`.

use std::ffi::CStr;

const ENCODING: &str = "C.UTF-8";

/// Makes names in every language fit, without changing the language itself. Comes before anything
/// else in the program: Chromium looks at the environment when it starts, its other processes
/// inherit it, and nothing else may run meanwhile.
pub(super) fn write_every_name() {
    if is_utf8() {
        return;
    }
    // It hides the variable below. Its other effect, the language, moves to where it is looked for.
    let everything = std::env::var_os("LC_ALL").filter(|locale| !locale.is_empty());
    #[expect(
        unsafe_code,
        reason = "the environment is not protected against other threads"
    )]
    // SAFETY: this is the first thing `main` does, as `run_subprocess_if_needed` requires: there is
    // no other thread to read the environment.
    unsafe {
        if let Some(locale) = everything {
            std::env::set_var("LANG", &locale);
            std::env::set_var("LC_MESSAGES", &locale);
            std::env::remove_var("LC_ALL");
        }
        std::env::set_var("LC_CTYPE", ENCODING);
    }
    if !is_utf8() {
        tracing::warn!("no locale of this system can write names in every language");
    }
}

/// Whether the locale named by the environment exists and writes in UTF-8.
fn is_utf8() -> bool {
    #[expect(unsafe_code, reason = "the C library is the one that knows")]
    // SAFETY: both functions accept these arguments. No other thread runs yet, so none changes the
    // locale while `nl_langinfo` answers; the text it gives is read at once.
    let encoding = unsafe {
        libc::setlocale(libc::LC_CTYPE, c"".as_ptr());
        CStr::from_ptr(libc::nl_langinfo(libc::CODESET))
    };
    encoding.to_bytes().eq_ignore_ascii_case(b"UTF-8")
}
