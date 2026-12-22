//! How the texts of the interface are written, in both languages.

#![allow(clippy::unwrap_used, reason = "a helper that fails fails its test")]

/// The files of this directory, without their tests and their comments.
fn sources() -> Vec<String> {
    let mut directories = vec![format!("{}/src/words", env!("CARGO_MANIFEST_DIR"))];
    let mut sources = Vec::new();
    while let Some(directory) = directories.pop() {
        for entry in std::fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                directories.push(path.to_str().unwrap().to_owned());
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            let code = text.split("#[cfg(test)]").next().unwrap_or_default();
            let lines = code.lines();
            let lines = lines.filter(|line| !line.trim_start().starts_with("//"));
            sources.push(lines.collect::<Vec<_>>().join("\n"));
        }
    }
    sources
}

/// The texts between quotes, each with whether it is the French one of a pair.
fn written() -> Vec<(bool, String)> {
    let mut found = Vec::new();
    for source in sources() {
        // None of these texts contains a quote.
        let mut parts = source.split('"');
        let mut before = parts.next().unwrap_or_default();
        while let (Some(text), Some(after)) = (parts.next(), parts.next()) {
            let text = text.replace("\\u{a0}", "\u{a0}");
            found.push((before.trim_end().ends_with('|'), text));
            before = after;
        }
    }
    assert!(found.len() > 1_000, "the texts are written in another way");
    found
}

#[test]
fn signs_never_go_to_the_next_line_alone() {
    const PLAIN: [&str; 7] = [" ?", " !", " ;", " :", " »", "« ", " …"];
    for (_, text) in written() {
        assert!(!PLAIN.iter().any(|sign| text.contains(sign)), "{text}");
    }
}

#[test]
fn french_sets_its_signs_apart() {
    for (_, text) in written().into_iter().filter(|(is_french, _)| *is_french) {
        let addresses = text.replace("://", "").replace("::", "");
        let mut before = ' ';
        for sign in addresses.chars() {
            let is_apart = before == '\u{a0}';
            assert!(!"?!;:»".contains(sign) || is_apart, "{text}");
            assert!(before != '«' || sign == '\u{a0}', "{text}");
            before = sign;
        }
    }
}

#[test]
fn apostrophes_and_dots_are_those_of_a_printer() {
    for (_, text) in written() {
        assert!(!text.contains('\'') && !text.contains("..."), "{text}");
    }
}
