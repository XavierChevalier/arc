//! Strong passwords from random bytes supplied by the caller.

/// What a generated password is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each class of characters is wanted or not"
)]
pub struct PasswordRecipe {
    /// Brought between [`Self::MIN_LENGTH`] and [`Self::MAX_LENGTH`].
    pub length: usize,
    pub lowercase: bool,
    pub uppercase: bool,
    pub digits: bool,
    pub symbols: bool,
    /// Leaves out `l`, `I`, `1`, `O`, `0`… for passwords read aloud or copied by hand.
    pub avoid_lookalikes: bool,
}

impl Default for PasswordRecipe {
    fn default() -> Self {
        Self {
            length: 20,
            lowercase: true,
            uppercase: true,
            digits: true,
            symbols: true,
            avoid_lookalikes: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum GeneratorError {
    #[error("no kind of character is allowed")]
    NothingAllowed,
    #[error("more random bytes are needed")]
    NotEnoughRandomness,
}

const LOWERCASE: &str = "abcdefghijklmnopqrstuvwxyz";
const UPPERCASE: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const DIGITS: &str = "0123456789";
/// Accepted by nearly every site.
const SYMBOLS: &str = "!#%*+-.=?@_";
const LOOKALIKES: &str = "lIoO01";
/// Enough for dozens of attempts, whatever the recipe.
const RANDOM_BYTES_PER_CHARACTER: usize = 64;

impl PasswordRecipe {
    pub const MIN_LENGTH: usize = 8;
    pub const MAX_LENGTH: usize = 128;

    /// How many random bytes to pass to [`generate_password`] for it to succeed in practice.
    pub fn random_bytes_needed(&self) -> usize {
        self.actual_length() * RANDOM_BYTES_PER_CHARACTER
    }

    fn actual_length(&self) -> usize {
        self.length.clamp(Self::MIN_LENGTH, Self::MAX_LENGTH)
    }

    /// The characters allowed, by class. Classes that are not wanted are left out.
    fn classes(&self) -> Vec<Vec<char>> {
        [
            (self.lowercase, LOWERCASE),
            (self.uppercase, UPPERCASE),
            (self.digits, DIGITS),
            (self.symbols, SYMBOLS),
        ]
        .into_iter()
        .filter(|(wanted, _)| *wanted)
        .map(|(_, class)| {
            class
                .chars()
                .filter(|c| !self.avoid_lookalikes || !LOOKALIKES.contains(*c))
                .collect()
        })
        .collect()
    }
}

/// Makes a password holding at least one character of each class.
///
/// Every password that fits the recipe is equally likely. Two tempting shortcuts would break
/// that: taking the remainder of a byte favours the first characters, and forcing a class into
/// a chosen place favours some arrangements. Bytes and passwords that do not fit are discarded
/// instead, which is why more bytes are asked than characters produced.
pub fn generate_password(recipe: &PasswordRecipe, random: &[u8]) -> Result<String, GeneratorError> {
    let classes = recipe.classes();
    let alphabet = classes.concat();
    if alphabet.is_empty() {
        return Err(GeneratorError::NothingAllowed);
    }
    // The largest multiple of the alphabet a byte can hold.
    let fair = 256 / alphabet.len() * alphabet.len();
    let characters: Vec<char> = random
        .iter()
        .map(|byte| usize::from(*byte))
        .filter(|value| *value < fair)
        .map(|value| alphabet[value % alphabet.len()])
        .collect();
    characters
        .chunks_exact(recipe.actual_length())
        .find(|candidate| {
            classes
                .iter()
                .all(|class| candidate.iter().any(|c| class.contains(c)))
        })
        .map(|candidate| candidate.iter().collect())
        .ok_or(GeneratorError::NotEnoughRandomness)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use std::collections::BTreeMap;

    const DIGITS_ONLY: PasswordRecipe = PasswordRecipe {
        length: 8,
        lowercase: false,
        uppercase: false,
        digits: true,
        symbols: false,
        avoid_lookalikes: false,
    };

    #[test]
    fn every_character_is_equally_likely() {
        let mut counts = BTreeMap::new();
        for byte in 0..=u8::MAX {
            if let Ok(password) = generate_password(&DIGITS_ONLY, &[byte; 8]) {
                *counts.entry(password).or_insert(0) += 1;
            }
        }
        assert_eq!(counts.len(), 10);
        assert!(counts.values().all(|count| *count == 25), "{counts:?}");
    }

    #[test]
    fn a_recipe_without_any_class_is_refused() {
        let recipe = PasswordRecipe {
            digits: false,
            ..DIGITS_ONLY
        };
        let result = generate_password(&recipe, &[0; 1_000]);
        assert_eq!(result, Err(GeneratorError::NothingAllowed));
    }

    #[test]
    fn too_few_random_bytes_are_an_error_rather_than_a_weaker_password() {
        for random in [&[][..], &[1; 7], &[255; 100]] {
            let result = generate_password(&DIGITS_ONLY, random);
            assert_eq!(result, Err(GeneratorError::NotEnoughRandomness));
        }
    }

    #[test]
    fn a_password_missing_a_class_is_never_returned() {
        // Zero always gives the same letter: no digit, no capital, no symbol.
        let result = generate_password(&PasswordRecipe::default(), &[0; 10_000]);
        assert_eq!(result, Err(GeneratorError::NotEnoughRandomness));
    }

    #[test]
    fn the_length_stays_within_reason() {
        let length = |length| {
            let recipe = PasswordRecipe {
                length,
                ..DIGITS_ONLY
            };
            let random = vec![7; recipe.random_bytes_needed()];
            generate_password(&recipe, &random).unwrap().len()
        };
        assert_eq!(length(0), PasswordRecipe::MIN_LENGTH);
        assert_eq!(length(33), 33);
        assert_eq!(length(usize::MAX), PasswordRecipe::MAX_LENGTH);
    }

    /// Bytes good enough for a test, from a seed.
    fn noise(seed: u64, length: usize) -> Vec<u8> {
        let mut state = seed | 1;
        std::iter::repeat_with(|| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 32) as u8
        })
        .take(length)
        .collect()
    }

    proptest! {
        #[test]
        fn a_password_follows_its_recipe(
            seed in any::<u64>(),
            length in 8_usize..64,
            (lowercase, uppercase, digits) in any::<(bool, bool, bool)>(),
            avoid_lookalikes in any::<bool>(),
        ) {
            let recipe = PasswordRecipe {
                length, lowercase, uppercase, digits, symbols: true, avoid_lookalikes,
            };
            let random = noise(seed, recipe.random_bytes_needed());
            let password = generate_password(&recipe, &random).unwrap();
            prop_assert_eq!(password.len(), length);
            prop_assert_eq!(password.contains(|c: char| c.is_ascii_lowercase()), lowercase);
            prop_assert_eq!(password.contains(|c: char| c.is_ascii_uppercase()), uppercase);
            prop_assert_eq!(password.contains(|c: char| c.is_ascii_digit()), digits);
            prop_assert!(password.contains(|c: char| SYMBOLS.contains(c)));
            prop_assert!(!avoid_lookalikes || !password.contains(|c: char| LOOKALIKES.contains(c)));
        }
    }
}
