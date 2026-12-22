//! Finishing an address the user goes to often, while it is being typed.

use super::frecency::frecency;
use crate::library::HistoryEntry;
use crate::time::Timestamp;
use crate::web_address::{brief_address, origin_of};
use std::borrow::Cow;
use std::collections::BTreeMap;

/// About three visits in the last days. Less is not a habit, and Enter must not surprise.
const HABIT: f32 = 2.0;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Completion {
    pub(super) url: String,
    /// What to append to the typed text.
    pub(super) suffix: String,
}

/// Completes the name of a site first, then, once a `/` is typed, the address of a page.
pub(super) fn complete(
    typed: &str,
    history: &[HistoryEntry],
    now: Timestamp,
) -> Option<Completion> {
    let typed = without_scheme_and_www(typed.trim_start());
    if typed.is_empty() || typed.contains(char::is_whitespace) {
        return None;
    }
    let is_page = typed.contains(['/', '?', '#']);
    let visits = history.iter().filter_map(|entry| {
        let address = brief_address(&entry.url);
        let is_candidate = entry.url.starts_with("http") && starts_with(&address, typed);
        is_candidate.then(|| Visited {
            entry,
            habit: frecency(entry.visit_count, entry.visited_at, now),
            address,
        })
    });
    if is_page {
        complete_page(typed, visits)
    } else {
        complete_site(typed, visits)
    }
}

/// A page of the history whose address starts with the typed text.
struct Visited<'a> {
    entry: &'a HistoryEntry,
    address: Cow<'a, str>,
    habit: f32,
}

/// The visits of all the pages of a site count together.
fn complete_site<'a>(typed: &str, visits: impl Iterator<Item = Visited<'a>>) -> Option<Completion> {
    // The page visited most tells the scheme, the port and whether `www.` is needed.
    let mut sites: BTreeMap<String, (f32, Visited<'a>)> = BTreeMap::new();
    for page in visits {
        let end = page.address.find(['/', '?', '#']);
        let host = &page.address[..end.unwrap_or(page.address.len())];
        if host.len() == typed.len() {
            // The name is complete, and the user has been there.
            return None;
        }
        if let Some((habit, favourite)) = sites.get_mut(host) {
            *habit += page.habit;
            if page.habit > favourite.habit {
                *favourite = page;
            }
        } else {
            sites.insert(host.to_owned(), (page.habit, page));
        }
    }
    let (host, (_, favourite)) = sites
        .into_iter()
        .filter(|(_, (habit, _))| *habit >= HABIT)
        .max_by(|(_, (a, _)), (_, (b, _))| a.total_cmp(b))?;
    Some(Completion {
        url: format!("{}/", origin_of(&favourite.entry.url)?),
        suffix: host[typed.len()..].to_owned(),
    })
}

fn complete_page<'a>(typed: &str, visits: impl Iterator<Item = Visited<'a>>) -> Option<Completion> {
    let mut best: Option<Visited<'a>> = None;
    for page in visits {
        if page.address.len() == typed.len() {
            return None;
        }
        let is_better = best.as_ref().is_none_or(|best| page.habit > best.habit);
        if page.habit >= HABIT && is_better {
            best = Some(page);
        }
    }
    best.map(|page| Completion {
        url: page.entry.url.clone(),
        suffix: page.address[typed.len()..].to_owned(),
    })
}

fn without_scheme_and_www(typed: &str) -> &str {
    ["https://", "http://", "www."]
        .iter()
        .fold(typed, |rest, prefix| {
            if starts_with(rest, prefix) {
                &rest[prefix.len()..]
            } else {
                rest
            }
        })
}

fn starts_with(text: &str, prefix: &str) -> bool {
    text.get(..prefix.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(prefix))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::ProfileId;
    use crate::time::DAY;

    const NOW: Timestamp = Timestamp(1_000 * DAY);

    fn visited(url: &str, visit_count: u32) -> HistoryEntry {
        HistoryEntry {
            id: 0,
            url: url.into(),
            title: String::new(),
            favicon: None,
            profile: ProfileId(1),
            visited_at: NOW,
            visit_count,
        }
    }

    fn completion(suffix: &str, url: &str) -> Completion {
        Completion {
            url: url.into(),
            suffix: suffix.into(),
        }
    }

    fn completed(typed: &str, history: &[HistoryEntry]) -> Option<Completion> {
        complete(typed, history, NOW)
    }

    #[test]
    fn the_name_of_a_frequent_site_is_completed() {
        let history = [
            visited("https://www.example.com/a", 2),
            visited("https://www.example.com/b", 2),
            visited("https://exotic.org/", 3),
        ];
        let example = "https://www.example.com/";
        assert_eq!(
            completed("ex", &history),
            Some(completion("ample.com", example))
        );
        assert_eq!(
            completed("EXA", &history),
            Some(completion("mple.com", example))
        );
        assert_eq!(
            completed("www.exa", &history),
            Some(completion("mple.com", example))
        );
        assert_eq!(
            completed("https://exa", &history),
            Some(completion("mple.com", example))
        );
        assert_eq!(
            completed("exo", &history),
            Some(completion("tic.org", "https://exotic.org/"))
        );
    }

    #[test]
    fn a_site_is_opened_the_way_it_usually_is() {
        let rare = visited("http://example.com/a", 1);
        let usual = visited("https://www.example.com/b", 9);
        for history in [[rare.clone(), usual.clone()], [usual, rare]] {
            let expected = completion("ample.com", "https://www.example.com/");
            assert_eq!(completed("ex", &history), Some(expected));
        }
    }

    #[test]
    fn a_site_seen_once_or_long_ago_is_not_completed() {
        assert_eq!(completed("ex", &[visited("https://example.com/", 1)]), None);
        let old = HistoryEntry {
            visited_at: Timestamp(0),
            ..visited("https://example.com/", 10)
        };
        assert_eq!(completed("ex", &[old]), None);
    }

    #[test]
    fn a_page_is_completed_after_the_slash() {
        let history = [
            visited("https://example.com/Docs/start", 5),
            visited("https://example.com/docs/end", 3),
        ];
        assert_eq!(
            completed("example.com/d", &history),
            Some(completion("ocs/start", "https://example.com/Docs/start"))
        );
    }

    #[test]
    fn an_address_already_complete_is_left_alone() {
        let history = [
            visited("https://example.co/", 1),
            visited("https://example.com/", 50),
            visited("https://example.com/a", 1),
            visited("https://example.com/ab", 50),
        ];
        assert_eq!(completed("example.co", &history), None);
        assert_eq!(completed("example.com/a", &history), None);
    }

    #[test]
    fn words_and_blanks_are_not_completed() {
        let history = [visited("https://example.com/", 50)];
        for typed in ["", " ", "ex ", "ex ample", "https://", "xample"] {
            assert_eq!(completed(typed, &history), None, "{typed}");
        }
    }

    #[test]
    fn the_port_belongs_to_the_site() {
        assert_eq!(
            completed("local", &[visited("http://localhost:3000/app", 9)]),
            Some(completion("host:3000", "http://localhost:3000/"))
        );
    }
}
