//! Which storages hold something. Chromium does not say it, but two of its databases name all those
//! that do.

use std::collections::BTreeSet;
use std::io::{self, ErrorKind};
use std::path::Path;

/// The first is about `localStorage`, the second about everything else.
const DATABASES: [&str; 2] = ["LocalStorage", "WebStorage/QuotaManager"];
/// What a Chromium that was killed had no time to put in its place.
const PARTS: [&str; 3] = ["", "-journal", "-wal"];
/// The first of these databases as it was before. It compresses what it holds, names included.
const FORMER: &str = "Local Storage";

/// Those of `keys` that hold something in this profile: all of them when nobody can tell.
///
/// To be called when Chromium does not run: it takes its time to write names down.
pub(super) fn holders(profile: &Path, keys: &BTreeSet<String>) -> io::Result<BTreeSet<String>> {
    if profile.join(FORMER).exists() {
        return Ok(keys.clone());
    }
    let mut holders = BTreeSet::new();
    for database in DATABASES {
        for part in PARTS {
            match std::fs::read(profile.join(format!("{database}{part}"))) {
                Ok(content) => holders.extend(named_in(&content, keys)),
                Err(error) if error.kind() == ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
        }
    }
    Ok(holders)
}

const AFTER_SCHEME: &[u8] = b"://";

/// The keys that can be read in a file, whatever the tables they are in.
///
/// Both may be long: each address of the file is looked up among the keys, rather than each key in
/// the file.
fn named_in(content: &[u8], keys: &BTreeSet<String>) -> BTreeSet<String> {
    let scheme = |key: &String| key.split_once("://").map(|(scheme, _)| scheme.to_owned());
    let schemes: BTreeSet<String> = keys.iter().filter_map(scheme).collect();
    let longest = keys.iter().map(String::len).max().unwrap_or_default();
    let mut named = BTreeSet::new();
    for (end, window) in content.windows(AFTER_SCHEME.len()).enumerate() {
        if window != AFTER_SCHEME {
            continue;
        }
        for scheme in &schemes {
            if content[..end].ends_with(scheme.as_bytes()) {
                let address = &content[end - scheme.len()..];
                named.extend(starts_of(&address[..longest.min(address.len())], keys));
            }
        }
    }
    named
}

/// The keys `address` starts with: that of a site by itself, and that of this site inside another.
fn starts_of<'a>(address: &[u8], keys: &'a BTreeSet<String>) -> impl Iterator<Item = String> + 'a {
    let address = String::from_utf8_lossy(address).into_owned();
    let origin = address
        .match_indices('/')
        .nth(2)
        .map(|(slash, _)| address[..=slash].to_owned());
    let same_origin = origin.into_iter().flat_map(|origin| {
        keys.range(origin.clone()..)
            .take_while(move |key| key.starts_with(&origin))
    });
    same_origin
        .filter(move |key| address.starts_with(key.as_str()))
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use tempfile::TempDir;

    const SHOP: &str = "https://shop.example/";
    const NEWS: &str = "http://news.example:8080/";
    const FRAMED: &str = "https://shop.example/^0http://news.example";

    fn keys(keys: &[&str]) -> BTreeSet<String> {
        keys.iter().map(|key| (*key).to_owned()).collect()
    }

    /// A profile in which Chromium left these files.
    fn profile(files: &[(&str, &[u8])]) -> TempDir {
        let profile = tempfile::tempdir().unwrap();
        for (name, content) in files {
            let path = profile.path().join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, content).unwrap();
        }
        profile
    }

    #[test]
    fn a_site_named_by_any_database_holds_something() {
        let profile = profile(&[
            (
                "LocalStorage",
                b"SQLite\0\x08https://shop.example/\0\x2f\xc1",
            ),
            (
                "WebStorage/QuotaManager-wal",
                b"\x01http://news.example:8080/_default",
            ),
        ]);
        let known = keys(&[SHOP, NEWS, "https://idle.example/"]);
        assert_eq!(
            holders(profile.path(), &known).unwrap(),
            keys(&[SHOP, NEWS])
        );
    }

    #[test]
    fn a_name_that_resembles_another_does_not_count() {
        let content = b"https://shop.example.org/ http://shop.example/ https://shop.example:8443/";
        let profile = profile(&[("LocalStorage", content)]);
        let known = keys(&[SHOP, FRAMED]);
        assert!(holders(profile.path(), &known).unwrap().is_empty());
    }

    #[test]
    fn a_site_is_told_from_itself_inside_another() {
        let profile = profile(&[("LocalStorage", FRAMED.as_bytes())]);
        let other = "https://shop.example/^0http://other.example";
        let found = holders(profile.path(), &keys(&[FRAMED, other])).unwrap();
        assert_eq!(found, keys(&[FRAMED]));
    }

    #[test]
    fn nobody_holds_anything_in_a_profile_without_databases() {
        let found = holders(profile(&[]).path(), &keys(&[SHOP])).unwrap();
        assert!(found.is_empty());
    }

    #[test]
    fn every_site_may_hold_something_when_a_database_cannot_be_read() {
        let former = profile(&[("Local Storage/leveldb/000003.log", b"compressed")]);
        assert_eq!(
            holders(former.path(), &keys(&[SHOP])).unwrap(),
            keys(&[SHOP])
        );
        let strange = profile(&[("LocalStorage/not a file", b"")]);
        assert!(holders(strange.path(), &keys(&[SHOP])).is_err());
    }

    proptest! {
        #[test]
        fn what_was_written_is_found_whatever_is_around(
            before in proptest::collection::vec(any::<u8>(), 0..40),
            after in proptest::collection::vec(any::<u8>(), 0..40),
            chosen in 0..3_usize,
        ) {
            let known = [SHOP, NEWS, FRAMED];
            let content = [&before, known[chosen].as_bytes(), &after].concat();
            prop_assert!(named_in(&content, &keys(&known)).contains(known[chosen]));
        }
    }
}
