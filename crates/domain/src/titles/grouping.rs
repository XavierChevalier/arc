//! Tidying the tabs of the day: those of a same site go together.

use super::site_name::SiteName;
use crate::ids::TabId;
use crate::web_address::{display_host, site_of};
use std::collections::BTreeMap;

/// A folder for a single tab would only hide it.
const MIN_GROUP: usize = 2;

/// What grouping needs to know about a tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TidyTab<'a> {
    pub tab: TabId,
    pub url: &'a str,
    pub title: &'a str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiteGroup {
    /// `example.com`
    pub site: String,
    /// As the site writes it when its titles tell: "Example".
    pub name: String,
    pub tabs: Vec<TabId>,
}

/// The outcome of a tidy-up. Every tab is in exactly one place.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TidyPlan {
    /// In the order in which the sites first appear.
    pub groups: Vec<SiteGroup>,
    /// Tabs that go with no other, in their order.
    pub alone: Vec<TabId>,
}

/// Groups tabs by site, keeping their order inside each group.
pub fn group_by_site(tabs: &[TidyTab<'_>]) -> TidyPlan {
    let mut sites: Vec<(String, Vec<TidyTab<'_>>)> = Vec::new();
    let mut positions: BTreeMap<String, usize> = BTreeMap::new();
    for tab in tabs {
        let Some(site) = site_of(tab.url) else {
            continue;
        };
        let position = *positions.entry(site.clone()).or_insert_with(|| {
            sites.push((site, Vec::new()));
            sites.len() - 1
        });
        sites[position].1.push(*tab);
    }
    let groups: Vec<_> = sites
        .into_iter()
        .filter(|(_, tabs)| tabs.len() >= MIN_GROUP)
        .map(|(site, tabs)| SiteGroup {
            name: name(&site, &tabs),
            tabs: tabs.iter().map(|tab| tab.tab).collect(),
            site,
        })
        .collect();
    let alone = tabs
        .iter()
        .map(|tab| tab.tab)
        .filter(|tab| groups.iter().all(|group| !group.tabs.contains(tab)))
        .collect();
    TidyPlan { groups, alone }
}

/// The way most titles sign, or the registered name with a capital.
fn name(site: &str, tabs: &[TidyTab<'_>]) -> String {
    let mut signatures: BTreeMap<&str, usize> = BTreeMap::new();
    let known = SiteName::of(site);
    for tab in tabs {
        // The pieces of a title are cut the same way as when it is tidied.
        if let Some(signature) = super::tidy::signature(tab.title, &known) {
            *signatures.entry(signature).or_default() += 1;
        }
    }
    let best = signatures.into_iter().max_by_key(|(_, count)| *count);
    best.map_or_else(
        || {
            let host = display_host(site);
            let label = host.split('.').next().unwrap_or_default();
            // `[::1]` and `127` are not names.
            if label.starts_with(char::is_alphabetic) {
                capitalised(label)
            } else {
                host
            }
        },
        |(signature, _)| signature.to_owned(),
    )
}

fn capitalised(word: &str) -> String {
    let mut chars = word.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn plan(tabs: &[(&str, &str)]) -> TidyPlan {
        let tabs: Vec<_> = tabs
            .iter()
            .zip(1..)
            .map(|((url, title), id)| TidyTab {
                tab: TabId(id),
                url,
                title,
            })
            .collect();
        group_by_site(&tabs)
    }

    #[test]
    fn tabs_of_a_site_go_together_and_the_others_stay_alone() {
        let plan = plan(&[
            ("https://example.com/a", "A"),
            ("https://other.test/", "Other"),
            ("https://github.com/x", "x"),
            ("https://docs.example.com/b", "B"),
            ("https://github.com/y", "y"),
            ("about:blank", ""),
        ]);
        let groups: Vec<_> = plan
            .groups
            .iter()
            .map(|group| (group.site.as_str(), group.name.as_str(), group.tabs.clone()))
            .collect();
        assert_eq!(
            groups,
            [
                ("example.com", "Example", vec![TabId(1), TabId(4)]),
                ("github.com", "Github", vec![TabId(3), TabId(5)]),
            ]
        );
        assert_eq!(plan.alone, [TabId(2), TabId(6)]);
    }

    #[test]
    fn a_group_is_named_the_way_the_site_signs() {
        let plan = plan(&[
            ("https://stackoverflow.com/1", "Sorting - Stack Overflow"),
            ("https://stackoverflow.com/2", "stackoverflow | Maps"),
            ("https://stackoverflow.com/3", "Sets - Stack Overflow"),
        ]);
        assert_eq!(plan.groups[0].name, "Stack Overflow");
    }

    #[test]
    fn a_numeric_address_keeps_its_digits_as_a_name() {
        let plan = plan(&[("http://127.0.0.1:80/", "a"), ("http://127.0.0.1:81/", "b")]);
        assert_eq!(plan.groups[0].name, "127.0.0.1");
    }

    proptest! {
        #[test]
        fn every_tab_ends_up_in_exactly_one_place(
            hosts in proptest::collection::vec("([ab]\\.)?[xyz]\\.test|", 0..30),
        ) {
            let urls: Vec<_> = hosts.iter().map(|host| format!("https://{host}/")).collect();
            let tabs: Vec<_> = urls.iter().map(|url| (url.as_str(), "")).collect();
            let plan = plan(&tabs);
            let mut placed: Vec<_> = plan.groups.iter().flat_map(|group| group.tabs.clone()).collect();
            prop_assert!(plan.groups.iter().all(|group| group.tabs.len() >= MIN_GROUP));
            placed.extend(plan.alone);
            placed.sort();
            let expected: Vec<_> = (1..=tabs.len() as u64).map(TabId).collect();
            prop_assert_eq!(placed, expected);
        }
    }
}
