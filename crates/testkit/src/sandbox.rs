//! Whether this machine lets Chromium isolate sites.

use std::fs;

/// The sandbox starts neither for root, whom containers run tests as, nor where the system keeps
/// ordinary users from making namespaces. Everywhere else tests should run with it, as users do.
pub fn is_possible() -> bool {
    let read = |path| fs::read_to_string(path).unwrap_or_default();
    allows(
        &read("/proc/self/status"),
        &read("/proc/sys/kernel/apparmor_restrict_unprivileged_userns"),
    )
}

fn allows(process: &str, restriction: &str) -> bool {
    let is_root = process.lines().any(|line| line.starts_with("Uid:\t0\t"));
    !is_root && restriction.trim() != "1"
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOT: &str = "Name:\tx\nUid:\t0\t0\t0\t0\n";
    const USER: &str = "Name:\tx\nUid:\t1000\t1000\t1000\t1000\n";

    #[test]
    fn ordinary_users_have_the_sandbox() {
        assert!(allows(USER, ""));
        assert!(allows(USER, "0\n"));
    }

    #[test]
    fn root_and_restricted_users_do_not() {
        assert!(!allows(ROOT, "0\n"));
        assert!(!allows(USER, "1\n"));
    }
}
