//! What the packages say about the program. One place, so that the systems agree.

use crate::failure::{Failure, Result};

pub(crate) const NAME: &str = "Solstice";
/// The program, its desktop entry, its icon and its package. The windows bear the same name, and
/// it is how desktops find their icon.
pub(crate) const PROGRAM: &str = "solstice";
/// How macOS and software centres tell applications apart. Permissions given by the user are
/// tied to it: it must not change once a version is out.
pub(crate) const IDENTIFIER: &str = "io.github.xavierchevalier.solstice";
pub(crate) const VERSION: &str = env!("CARGO_PKG_VERSION");
pub(crate) const SUMMARY: &str = "A calm browser with your tabs on the side";

/// Replaces every `{{name}}` of a template. A name that nobody gives is an error, since it would
/// end up in front of users.
pub(crate) fn fill(template: &str, values: &[(&str, &str)]) -> Result<String> {
    let mut text = String::with_capacity(template.len());
    let mut rest = template;
    while let Some((before, after)) = rest.split_once("{{") {
        let (name, after) = after
            .split_once("}}")
            .ok_or_else(|| Failure::Refused("a `{{` of the template is not closed".into()))?;
        let value = values.iter().find(|(known, _)| *known == name);
        let (_, value) = value
            .ok_or_else(|| Failure::Refused(format!("nobody gives {name} to the template")))?;
        text.extend([before, value]);
        rest = after;
    }
    text.push_str(rest);
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_take_the_place_of_their_names() {
        let filled = fill("{{a}} and {{b}}, {{a}}!", &[("a", "sun"), ("b", "moon")]);
        assert_eq!(filled.unwrap(), "sun and moon, sun!");
    }

    #[test]
    fn a_name_without_value_and_an_open_brace_are_errors() {
        assert!(fill("{{missing}}", &[]).is_err());
        assert!(fill("{{a", &[("a", "sun")]).is_err());
    }
}
