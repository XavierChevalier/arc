use std::collections::hash_map::RandomState;
use std::fs::File;
use std::hash::{BuildHasher, Hasher};
use std::io::Read;

/// Names that pages cannot guess, drawn once per run.
#[derive(Clone, Debug)]
pub(crate) struct Names {
    /// Isolated world of our own script.
    pub(crate) world: String,
    /// Isolated world of the user's tweaks.
    pub(crate) tweaks: String,
    /// Function through which our script reports, visible in our world only.
    pub(crate) binding: String,
    /// Event that stands for a call to `print()`.
    pub(crate) print: String,
    /// Marks the element that fills the page. The page sees it.
    pub(crate) theatre: String,
}

impl Names {
    pub(crate) fn random() -> Self {
        Self {
            world: name("w"),
            tweaks: name("t"),
            binding: name("b"),
            print: name("p"),
            theatre: name("v"),
        }
    }
}

fn name(prefix: &str) -> String {
    format!("{prefix}{:032x}", u128::from_le_bytes(random_bytes()))
}

fn random_bytes() -> [u8; 16] {
    let mut bytes = [0; 16];
    let read = File::open("/dev/urandom").and_then(|mut source| source.read_exact(&mut bytes));
    if read.is_err() {
        // The standard library seeds its hash maps from the system as well. The names are one
        // line of defence among others, so this is good enough where the device is missing.
        for half in bytes.as_chunks_mut::<8>().0 {
            half.copy_from_slice(&RandomState::new().build_hasher().finish().to_le_bytes());
        }
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_differ_from_one_another_and_from_one_run_to_the_next() {
        let (one, two) = (Names::random(), Names::random());
        assert_ne!(one.binding, two.binding);
        assert_ne!(one.world[1..], one.binding[1..]);
        assert!(
            one.binding
                .chars()
                .all(|character| character.is_ascii_alphanumeric())
        );
    }
}
