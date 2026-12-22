use zeroize::Zeroize;

/// A password in transit. Its `Debug` form never shows it, so it cannot leak through logs.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn reveal(&self) -> &str {
        &self.0
    }
}

/// Leaves no readable copy in freed memory.
impl Drop for Secret {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(…)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::engine::EngineEvent;
    use solstice_domain::ids::TabId;

    #[test]
    fn a_secret_never_shows_up_in_debug_output() {
        let event = EngineEvent::LoginSubmitted {
            tab: TabId(1),
            origin: "https://example.com".into(),
            username: "ada".into(),
            password: Secret::new("hunter2"),
        };
        assert!(!format!("{event:?}").contains("hunter2"));
    }
}
