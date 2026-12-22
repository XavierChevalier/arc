//! How large each site is shown.
//!
//! Chromium has one zoom for all the pages of a host in a profile, whatever tab they are in. A zoom
//! that belonged to a tab would make the tabs of a site fight over it.

use super::zoom::{DEFAULT_ZOOM, zoom_factor, zoom_percent};
use crate::ids::ProfileId;
use crate::web_address::host_of;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use url::Url;

const NATURAL: u32 = 100;
const SOURCE: &str = "view-source:";

/// As it is saved.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiteZoom {
    pub profile: ProfileId,
    pub site: String,
    pub percent: u32,
}

/// The sites that are not shown at their natural size, per profile.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "Vec<SiteZoom>", into = "Vec<SiteZoom>")]
pub struct Zooms(BTreeMap<(ProfileId, String), u32>);

impl Zooms {
    /// How large the site of an address is shown; 1 is its natural size.
    pub fn factor(&self, profile: ProfileId, address: &str) -> f64 {
        let known = site(address).and_then(|site| self.0.get(&(profile, site)));
        known.map_or(DEFAULT_ZOOM, |percent| zoom_factor(*percent))
    }

    /// Shows every page of the site of an address at this size. Without effect on what is not an
    /// address.
    pub fn set(&mut self, profile: ProfileId, address: &str, factor: f64) {
        if let Some(site) = site(address) {
            self.set_percent(profile, site, zoom_percent(factor));
        }
    }

    fn set_percent(&mut self, profile: ProfileId, site: String, percent: u32) {
        if percent == NATURAL {
            self.0.remove(&(profile, site));
        } else {
            self.0.insert((profile, site), percent);
        }
    }

    /// Whether a site of this profile has a size of its own.
    pub fn has_some_in(&self, profile: ProfileId) -> bool {
        self.0.keys().any(|(known, _)| *known == profile)
    }

    /// Forgets the profiles that are not wanted.
    pub fn retain_profiles(&mut self, is_wanted: impl Fn(ProfileId) -> bool) {
        self.0.retain(|(profile, _), _| is_wanted(*profile));
    }
}

/// What has one zoom: a host, like in Chromium. Addresses without any, such as those of files, go
/// by kind: their names would fill the list, and tell what is on the computer.
fn site(address: &str) -> Option<String> {
    let address = address.trim();
    // A source is as large as its page, for Chromium too.
    let address = address.strip_prefix(SOURCE).unwrap_or(address);
    match host_of(address) {
        Some(host) => Some(host.trim_end_matches('.').to_owned()),
        None => Some(format!("{}:", Url::parse(address).ok()?.scheme())),
    }
}

/// Files may have been edited by hand: what [`Zooms::set`] would not have written is corrected.
impl From<Vec<SiteZoom>> for Zooms {
    fn from(saved: Vec<SiteZoom>) -> Self {
        let mut zooms = Self::default();
        for SiteZoom {
            profile,
            site,
            percent,
        } in saved
        {
            zooms.set_percent(profile, site, zoom_percent(zoom_factor(percent)));
        }
        zooms
    }
}

impl From<Zooms> for Vec<SiteZoom> {
    fn from(zooms: Zooms) -> Self {
        let sites = zooms.0.into_iter();
        sites
            .map(|((profile, site), percent)| SiteZoom {
                profile,
                site,
                percent,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    const PROFILE: ProfileId = ProfileId(1);
    const OTHER: ProfileId = ProfileId(2);
    const ARTICLE: &str = "https://news.example/an-article";

    fn percent(zooms: &Zooms, address: &str) -> u32 {
        zoom_percent(zooms.factor(PROFILE, address))
    }

    fn zoomed(address: &str, factor: f64) -> Zooms {
        let mut zooms = Zooms::default();
        zooms.set(PROFILE, address, factor);
        zooms
    }

    #[test]
    fn every_page_of_a_site_has_its_zoom() {
        let zooms = zoomed(ARTICLE, 1.5);
        for address in [
            ARTICLE,
            "https://news.example/",
            "http://NEWS.example:8080/another?page=2",
            "https://news.example./",
            "view-source:https://news.example/an-article",
        ] {
            assert_eq!(percent(&zooms, address), 150, "{address}");
        }
    }

    #[test]
    fn the_other_sites_and_profiles_keep_their_size() {
        let zooms = zoomed(ARTICLE, 1.5);
        for address in ["https://sport.example/", "https://m.news.example/", ""] {
            assert_eq!(percent(&zooms, address), 100, "{address}");
        }
        assert_eq!(zoom_percent(zooms.factor(OTHER, ARTICLE)), 100);
    }

    #[test]
    fn files_have_one_zoom_and_their_names_are_not_kept() {
        let zooms = zoomed("file:///home/ada/secret-plans.html", 0.5);
        assert_eq!(percent(&zooms, "file:///home/ada/other.html"), 50);
        assert_eq!(
            percent(&zooms, "view-source:file:///home/ada/other.html"),
            50
        );
        let saved = serde_json::to_string(&zooms).unwrap();
        assert!(!saved.contains("secret"), "{saved}");
    }

    #[test]
    fn a_site_back_to_its_natural_size_is_forgotten() {
        let mut zooms = zoomed(ARTICLE, 1.5);
        zooms.set(PROFILE, ARTICLE, 1.0);
        assert_eq!(zooms, Zooms::default());
    }

    #[test]
    fn what_is_not_an_address_has_no_zoom() {
        assert_eq!(zoomed("", 1.5), Zooms::default());
        assert_eq!(zoomed("not an address", 1.5), Zooms::default());
    }

    #[test]
    fn forgetting_a_profile_leaves_the_others() {
        let mut zooms = zoomed(ARTICLE, 1.5);
        zooms.set(OTHER, ARTICLE, 2.0);
        zooms.retain_profiles(|profile| profile != PROFILE);
        assert!(!zooms.has_some_in(PROFILE) && zooms.has_some_in(OTHER));
    }

    #[test]
    fn a_file_edited_by_hand_cannot_make_a_site_impossible_to_read() {
        let saved = r#"[
            {"profile":1,"site":"news.example","percent":100000},
            {"profile":1,"site":"sport.example","percent":0},
            {"profile":1,"site":"weather.example","percent":100}
        ]"#;
        let zooms: Zooms = serde_json::from_str(saved).unwrap();
        assert_eq!(percent(&zooms, "https://news.example/"), 500);
        assert_eq!(percent(&zooms, "https://sport.example/"), 25);
        assert_eq!(Vec::from(zooms).len(), 2);
    }

    proptest! {
        #[test]
        fn zooms_survive_being_saved(
            sites in proptest::collection::vec((0_u64..3, 0_u8..4, any::<f64>()), 0..20),
        ) {
            let mut zooms = Zooms::default();
            for (profile, site, factor) in sites {
                zooms.set(ProfileId(profile), &format!("https://site{site}.test/"), factor);
            }
            let saved = serde_json::to_string(&zooms).unwrap();
            prop_assert_eq!(serde_json::from_str::<Zooms>(&saved).unwrap(), zooms);
        }

        #[test]
        fn a_site_is_shown_at_the_size_it_was_given(factor in 0.25_f64..5.0) {
            prop_assert_eq!(percent(&zoomed(ARTICLE, factor), ARTICLE), zoom_percent(factor));
        }
    }
}
