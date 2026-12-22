use solstice_application::ports::storage::{RandomBytes, StorageError};

/// Bytes nobody can guess, to make a password of. Answers `VaultRequest::DrawRandomBytes`.
pub fn random_bytes(count: usize) -> Result<RandomBytes, StorageError> {
    let mut bytes = vec![0; count];
    getrandom::fill(&mut bytes).map_err(|error| StorageError::Failed(error.to_string()))?;
    Ok(RandomBytes::new(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_are_as_many_bytes_as_asked_and_never_the_same() {
        let first = random_bytes(64).unwrap();
        assert_eq!(first.as_slice().len(), 64);
        assert_ne!(first, random_bytes(64).unwrap());
    }

    #[test]
    fn they_do_not_show_in_logs() {
        assert_eq!(
            format!("{:?}", random_bytes(3).unwrap()),
            "RandomBytes(…)"
        );
    }
}
