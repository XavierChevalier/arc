//! What pages hold in memory stays there.

/// Keeps the system from writing the memory of this process down if it crashes.
///
/// It would hold what the page knew, passwords included, on the disk. It also takes long: the
/// system shows gigabytes of empty space to the service that studies crashes, and only says that
/// the process is gone once this service is done.
pub(super) fn never_write_down() {
    // Not zero, which does not apply to such a service. One byte does, and suits nobody.
    let nothing = libc::rlimit {
        rlim_cur: 1,
        rlim_max: 1,
    };
    #[expect(unsafe_code, reason = "the standard library does not set limits")]
    // SAFETY: the structure outlives the call, which only reads it.
    let set = unsafe { libc::setrlimit(libc::RLIMIT_CORE, &raw const nothing) };
    if set != 0 {
        tracing::warn!("the memory of a page that crashes may reach the disk");
    }
}
