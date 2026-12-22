//! The answers the user gave, per profile and site.

use super::{Origin, PermissionDecision, PermissionGrant, PermissionKind};
use crate::ids::ProfileId;
use serde::{Deserialize, Serialize};

/// Holds at most one answer per profile, origin and permission, in a stable order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "Vec<PermissionGrant>", into = "Vec<PermissionGrant>")]
pub struct Grants(Vec<PermissionGrant>);

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum GrantError {
    #[error("this page does not belong to a site that can be remembered")]
    NoSite,
    #[error("this permission is asked every time")]
    NotRemembered,
}

impl Grants {
    /// Remembers an answer, replacing the previous one.
    pub fn set(
        &mut self,
        profile: ProfileId,
        origin: &str,
        permission: PermissionKind,
        decision: PermissionDecision,
    ) -> Result<(), GrantError> {
        if !permission.can_be_remembered() {
            return Err(GrantError::NotRemembered);
        }
        let origin = Origin::parse(origin)
            .filter(Origin::is_specific)
            .ok_or(GrantError::NoSite)?;
        let grant = PermissionGrant {
            profile,
            origin: origin.as_str().into(),
            permission,
            decision,
        };
        match self.position(profile, origin.as_str(), permission) {
            Ok(index) => self.0[index] = grant,
            Err(index) => self.0.insert(index, grant),
        }
        Ok(())
    }

    /// The user will be asked again. Returns whether there was something to forget.
    pub fn reset(&mut self, profile: ProfileId, origin: &str, permission: PermissionKind) -> bool {
        let Some(origin) = Origin::parse(origin) else {
            return false;
        };
        let position = self.position(profile, origin.as_str(), permission);
        if let Ok(index) = position {
            self.0.remove(index);
        }
        position.is_ok()
    }

    /// Forgets every answer about a site.
    pub fn reset_origin(&mut self, profile: ProfileId, origin: &str) {
        if let Some(origin) = Origin::parse(origin) {
            self.0
                .retain(|grant| grant.profile != profile || grant.origin != origin.as_str());
        }
    }

    /// Forgets a whole profile, when it is deleted or cleared.
    pub fn reset_profile(&mut self, profile: ProfileId) {
        self.0.retain(|grant| grant.profile != profile);
    }

    /// The answers about a site.
    pub fn for_origin(
        &self,
        profile: ProfileId,
        origin: &str,
    ) -> impl Iterator<Item = &PermissionGrant> {
        let origin = Origin::parse(origin);
        self.for_profile(profile).filter(move |grant| {
            origin
                .as_ref()
                .is_some_and(|origin| grant.origin == origin.as_str())
        })
    }

    /// Every answer given in a profile, grouped by site.
    pub fn for_profile(&self, profile: ProfileId) -> impl Iterator<Item = &PermissionGrant> {
        self.0.iter().filter(move |grant| grant.profile == profile)
    }

    pub(super) fn decision(
        &self,
        profile: ProfileId,
        origin: &Origin,
        permission: PermissionKind,
    ) -> Option<PermissionDecision> {
        self.position(profile, origin.as_str(), permission)
            .ok()
            .map(|index| self.0[index].decision)
    }

    /// Where the grant is, or where it should be inserted.
    fn position(
        &self,
        profile: ProfileId,
        origin: &str,
        permission: PermissionKind,
    ) -> Result<usize, usize> {
        self.0.binary_search_by(|grant| {
            (grant.profile, grant.origin.as_str(), grant.permission)
                .cmp(&(profile, origin, permission))
        })
    }
}

/// Files may have been edited by hand: what [`Grants::set`] would refuse is left out.
impl From<Vec<PermissionGrant>> for Grants {
    fn from(entries: Vec<PermissionGrant>) -> Self {
        let mut grants = Self::default();
        for entry in entries {
            // A grant that is not valid is worth nothing: the user will be asked again.
            let _ = grants.set(
                entry.profile,
                &entry.origin,
                entry.permission,
                entry.decision,
            );
        }
        grants
    }
}

impl From<Grants> for Vec<PermissionGrant> {
    fn from(grants: Grants) -> Self {
        grants.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use PermissionDecision::{Allow, Deny};
    use PermissionKind::{Camera, Geolocation, ScreenCapture};
    use proptest::prelude::*;

    const PROFILE: ProfileId = ProfileId(1);
    const OTHER: ProfileId = ProfileId(2);
    const SITE: &str = "https://example.com";

    fn listed(grants: &Grants, profile: ProfileId) -> Vec<(String, PermissionKind)> {
        grants
            .for_profile(profile)
            .map(|grant| (grant.origin.clone(), grant.permission))
            .collect()
    }

    #[test]
    fn answering_again_replaces_the_answer_whatever_the_spelling_of_the_site() {
        let mut grants = Grants::default();
        grants.set(PROFILE, SITE, Camera, Allow).unwrap();
        grants
            .set(PROFILE, "https://EXAMPLE.com:443/call", Camera, Deny)
            .unwrap();
        let answers: Vec<_> = grants.for_origin(PROFILE, SITE).collect();
        assert_eq!(answers.len(), 1);
        assert_eq!(answers[0].decision, Deny);
    }

    #[test]
    fn a_screen_is_never_shared_by_habit() {
        let mut grants = Grants::default();
        let result = grants.set(PROFILE, SITE, ScreenCapture, Allow);
        assert_eq!(result, Err(GrantError::NotRemembered));
        assert_eq!(grants, Grants::default());
    }

    #[test]
    fn nothing_is_remembered_for_local_files_nor_for_documents_without_a_site() {
        let mut grants = Grants::default();
        for origin in ["file:///home/ada/a.html", "null"] {
            let result = grants.set(PROFILE, origin, Camera, Allow);
            assert_eq!(result, Err(GrantError::NoSite), "{origin}");
            assert!(!grants.reset(PROFILE, origin, Camera), "{origin}");
        }
    }

    #[test]
    fn resetting_a_permission_leaves_the_others() {
        let mut grants = Grants::default();
        grants.set(PROFILE, SITE, Camera, Allow).unwrap();
        grants.set(PROFILE, SITE, Geolocation, Allow).unwrap();
        assert!(grants.reset(PROFILE, SITE, Camera));
        assert!(!grants.reset(PROFILE, SITE, Camera));
        assert_eq!(listed(&grants, PROFILE), [(SITE.into(), Geolocation)]);
    }

    #[test]
    fn resetting_a_site_leaves_the_other_sites_and_profiles() {
        let mut grants = Grants::default();
        for (profile, origin) in [
            (PROFILE, SITE),
            (PROFILE, "https://example.org"),
            (OTHER, SITE),
        ] {
            grants.set(profile, origin, Camera, Allow).unwrap();
        }
        grants.reset_origin(PROFILE, SITE);
        let kept = [("https://example.org".into(), Camera)];
        assert_eq!(listed(&grants, PROFILE), kept);
        assert_eq!(listed(&grants, OTHER), [(SITE.into(), Camera)]);
    }

    #[test]
    fn deleting_a_profile_forgets_its_answers_only() {
        let mut grants = Grants::default();
        grants.set(PROFILE, SITE, Camera, Allow).unwrap();
        grants.set(OTHER, SITE, Camera, Allow).unwrap();
        grants.reset_profile(PROFILE);
        assert!(listed(&grants, PROFILE).is_empty());
        assert_eq!(listed(&grants, OTHER).len(), 1);
    }

    #[test]
    fn a_file_edited_by_hand_cannot_smuggle_a_lasting_screen_capture() {
        let file = r#"[
            {"profile":1,"origin":"https://example.com","permission":"screen-capture","decision":"allow"},
            {"profile":1,"origin":"HTTPS://Example.com/","permission":"camera","decision":"allow"}
        ]"#;
        let grants: Grants = serde_json::from_str(file).unwrap();
        assert_eq!(listed(&grants, PROFILE), [(SITE.into(), Camera)]);
    }

    proptest! {
        #[test]
        fn grants_survive_being_saved(
            entries in proptest::collection::vec(
                (0_u64..3, 0_u8..4, 0..PermissionKind::ALL.len(), any::<bool>()),
                0..20,
            ),
        ) {
            let mut grants = Grants::default();
            for (profile, site, permission, allow) in entries {
                let _ = grants.set(
                    ProfileId(profile),
                    &format!("https://site{site}.test"),
                    PermissionKind::ALL[permission],
                    if allow { Allow } else { Deny },
                );
            }
            let saved = serde_json::to_string(&grants).unwrap();
            prop_assert_eq!(serde_json::from_str::<Grants>(&saved).unwrap(), grants);
        }
    }
}
