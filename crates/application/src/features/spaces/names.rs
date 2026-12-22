//! Names nobody has yet.

/// `name`, or `name 2`, `name 3`… when it is taken.
pub(crate) fn unused_name<'a>(name: &str, taken: impl Iterator<Item = &'a str> + Clone) -> String {
    let is_free = |candidate: &str| !taken.clone().any(|other| other == candidate);
    if is_free(name) {
        return name.to_owned();
    }
    let mut number = 2_usize;
    loop {
        let candidate = format!("{name} {number}");
        // There are fewer names than numbers.
        if is_free(&candidate) {
            return candidate;
        }
        number += 1;
    }
}
