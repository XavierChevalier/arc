//! Whether to propose saving a password after a login.

use super::CredentialSummary;
use crate::ids::{CredentialId, ProfileId};
use crate::permissions::Origin;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// A login form that was just sent. The password itself stays with the vault.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SubmittedLogin<'a> {
    pub profile: ProfileId,
    pub origin: &'a str,
    pub username: &'a str,
    pub has_password: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SaveOffer {
    Nothing,
    Save,
    /// The account is known. To be dropped when the vault already holds this very password.
    Update(CredentialId),
}

/// What to propose once `login` succeeded, given what is already saved.
pub fn offer_after_login(
    known: &[CredentialSummary],
    never: &NeverSave,
    login: SubmittedLogin<'_>,
) -> SaveOffer {
    let Some(origin) = Origin::parse(login.origin).filter(Origin::is_specific) else {
        return SaveOffer::Nothing;
    };
    if !login.has_password || never.contains(login.profile, origin.as_str()) {
        return SaveOffer::Nothing;
    }
    let here: Vec<_> = known
        .iter()
        .filter(|credential| credential.profile == login.profile)
        .filter(|credential| Origin::parse(&credential.origin).as_ref() == Some(&origin))
        .collect();
    let username = login.username.trim();
    let account = here
        .iter()
        .find(|credential| credential.username == username)
        .or_else(|| {
            here.iter()
                .find(|credential| same_account(&credential.username, username))
        });
    match (account, here.as_slice()) {
        (Some(account), _) => SaveOffer::Update(account.id),
        // Forms that confirm or change a password often leave the name out.
        (None, [only]) if username.is_empty() => SaveOffer::Update(only.id),
        _ => SaveOffer::Save,
    }
}

/// Case never matters in the addresses people use as names; it may in other names.
fn same_account(a: &str, b: &str) -> bool {
    a.contains('@') && a.to_lowercase() == b.to_lowercase()
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct NeverSaveSite {
    pub profile: ProfileId,
    pub origin: String,
}

/// The sites where the user does not want to hear about passwords.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "Vec<NeverSaveSite>", into = "Vec<NeverSaveSite>")]
pub struct NeverSave(BTreeSet<NeverSaveSite>);

impl NeverSave {
    /// Returns whether the site was added: it may be there already, or not be a site.
    pub fn add(&mut self, profile: ProfileId, origin: &str) -> bool {
        site(profile, origin).is_some_and(|site| self.0.insert(site))
    }

    /// Returns whether there was something to remove.
    pub fn remove(&mut self, profile: ProfileId, origin: &str) -> bool {
        site(profile, origin).is_some_and(|site| self.0.remove(&site))
    }

    pub fn contains(&self, profile: ProfileId, origin: &str) -> bool {
        site(profile, origin).is_some_and(|site| self.0.contains(&site))
    }

    /// The origins of a profile, in alphabetical order.
    pub fn for_profile(&self, profile: ProfileId) -> impl Iterator<Item = &str> {
        self.0
            .iter()
            .filter(move |site| site.profile == profile)
            .map(|site| site.origin.as_str())
    }

    /// Forgets a whole profile, when it is deleted.
    pub fn reset_profile(&mut self, profile: ProfileId) {
        self.0.retain(|site| site.profile != profile);
    }
}

fn site(profile: ProfileId, origin: &str) -> Option<NeverSaveSite> {
    let origin = Origin::parse(origin).filter(Origin::is_specific)?;
    Some(NeverSaveSite {
        profile,
        origin: origin.as_str().into(),
    })
}

impl From<Vec<NeverSaveSite>> for NeverSave {
    fn from(sites: Vec<NeverSaveSite>) -> Self {
        let mut never = Self::default();
        for site in sites {
            never.add(site.profile, &site.origin);
        }
        never
    }
}

impl From<NeverSave> for Vec<NeverSaveSite> {
    fn from(never: NeverSave) -> Self {
        never.0.into_iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::Timestamp;

    const PROFILE: ProfileId = ProfileId(1);
    const SITE: &str = "https://example.com";

    fn saved(id: u64, origin: &str, username: &str) -> CredentialSummary {
        CredentialSummary {
            id: CredentialId(id),
            profile: PROFILE,
            origin: origin.into(),
            username: username.into(),
            updated_at: Timestamp(0),
        }
    }

    fn login(username: &str) -> SubmittedLogin<'_> {
        SubmittedLogin {
            profile: PROFILE,
            origin: SITE,
            username,
            has_password: true,
        }
    }

    fn offer(known: &[CredentialSummary], login: SubmittedLogin<'_>) -> SaveOffer {
        offer_after_login(known, &NeverSave::default(), login)
    }

    #[test]
    fn a_new_account_is_offered_to_be_saved() {
        assert_eq!(offer(&[], login("ada")), SaveOffer::Save);
        assert_eq!(
            offer(&[saved(1, SITE, "bob")], login("ada")),
            SaveOffer::Save
        );
    }

    #[test]
    fn a_known_account_is_offered_to_be_updated() {
        let known = [saved(1, SITE, "ada"), saved(2, SITE, "Bob@Example.com")];
        assert_eq!(
            offer(&known, login(" ada ")),
            SaveOffer::Update(CredentialId(1))
        );
        let by_mail = offer(&known, login("bob@example.com"));
        assert_eq!(by_mail, SaveOffer::Update(CredentialId(2)));
    }

    #[test]
    fn names_that_differ_by_case_are_different_accounts_unless_they_are_mail_addresses() {
        assert_eq!(
            offer(&[saved(1, SITE, "ada")], login("Ada")),
            SaveOffer::Save
        );
    }

    #[test]
    fn a_form_without_a_name_updates_the_only_account_of_the_site() {
        let one = [saved(1, SITE, "ada")];
        let two = [saved(1, SITE, "ada"), saved(2, SITE, "bob")];
        assert_eq!(offer(&one, login("")), SaveOffer::Update(CredentialId(1)));
        assert_eq!(offer(&two, login("")), SaveOffer::Save);
    }

    #[test]
    fn an_account_of_another_origin_or_profile_is_not_updated() {
        let elsewhere = [saved(1, "https://login.example.com", "ada")];
        assert_eq!(offer(&elsewhere, login("ada")), SaveOffer::Save);
        let other_profile = SubmittedLogin {
            profile: ProfileId(2),
            ..login("ada")
        };
        assert_eq!(
            offer(&[saved(1, SITE, "ada")], other_profile),
            SaveOffer::Save
        );
    }

    #[test]
    fn nothing_is_offered_without_a_password_or_without_a_site() {
        let empty = SubmittedLogin {
            has_password: false,
            ..login("ada")
        };
        let nowhere = SubmittedLogin {
            origin: "null",
            ..login("ada")
        };
        let file = SubmittedLogin {
            origin: "file:///a.html",
            ..login("ada")
        };
        for login in [empty, nowhere, file] {
            assert_eq!(offer(&[], login), SaveOffer::Nothing);
        }
    }

    #[test]
    fn the_user_can_silence_a_site_and_change_their_mind() {
        let mut never = NeverSave::default();
        assert!(never.add(PROFILE, "https://EXAMPLE.com/login"));
        assert!(!never.add(PROFILE, SITE));
        let silenced = offer_after_login(&[], &never, login("ada"));
        assert_eq!(silenced, SaveOffer::Nothing);
        assert!(!never.contains(ProfileId(2), SITE));
        assert!(!never.contains(PROFILE, "https://www.example.com"));

        assert!(never.remove(PROFILE, SITE));
        assert_eq!(
            offer_after_login(&[], &never, login("ada")),
            SaveOffer::Save
        );
    }

    #[test]
    fn silenced_sites_survive_being_saved_and_leave_with_their_profile() {
        let mut never = NeverSave::default();
        never.add(PROFILE, SITE);
        never.add(ProfileId(2), "https://example.org");
        let saved = serde_json::to_string(&never).unwrap();
        assert_eq!(serde_json::from_str::<NeverSave>(&saved).unwrap(), never);
        never.reset_profile(PROFILE);
        assert_eq!(never.for_profile(PROFILE).count(), 0);
        let kept: Vec<_> = never.for_profile(ProfileId(2)).collect();
        assert_eq!(kept, ["https://example.org"]);
    }
}
