//! Whether a site may use a feature, without the user being asked more than needed.

use super::{Grants, Origin, PermissionDecision, PermissionKind};
use crate::ids::ProfileId;

/// The answer to give to a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PermissionOutcome {
    Allowed,
    Denied,
    /// The user decides.
    Ask,
}

/// What is known when a page asks for a feature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PermissionRequest<'a> {
    pub profile: ProfileId,
    /// An origin or any address of the page.
    pub origin: &'a str,
    /// The page asks because the user just clicked or typed in it.
    pub user_gesture: bool,
}

impl PermissionKind {
    /// Features that expose the user or the computer. On a page that anyone on the network could
    /// have altered, a grant would benefit whoever did.
    pub fn needs_secure_origin(self) -> bool {
        match self {
            Self::Camera
            | Self::Microphone
            | Self::ScreenCapture
            | Self::Geolocation
            | Self::Notifications
            | Self::ClipboardRead
            | Self::MidiSysex
            | Self::KeyboardLock
            | Self::IdleDetection
            | Self::StorageAccess
            | Self::LocalFonts
            | Self::WindowManagement
            | Self::ProtectedMedia => true,
            Self::PointerLock | Self::MultipleDownloads | Self::OpenExternalApp => false,
        }
    }

    /// Questions that make no sense out of the blue. Refusing them silently is what stops pages
    /// from asking as soon as they open.
    pub fn needs_gesture(self) -> bool {
        match self {
            Self::ScreenCapture
            | Self::Notifications
            | Self::ClipboardRead
            | Self::PointerLock
            | Self::KeyboardLock
            | Self::IdleDetection
            | Self::StorageAccess
            | Self::LocalFonts
            | Self::WindowManagement
            | Self::OpenExternalApp => true,
            Self::Camera
            | Self::Microphone
            | Self::Geolocation
            | Self::MidiSysex
            | Self::ProtectedMedia
            // Without a gesture is precisely when several downloads deserve a question.
            | Self::MultipleDownloads => false,
        }
    }

    /// Whether an answer may be remembered. What is on the screen changes every time, and
    /// exclusive messages can rewrite the firmware of an instrument.
    pub fn can_be_remembered(self) -> bool {
        !matches!(self, Self::ScreenCapture | Self::MidiSysex)
    }
}

/// Rules on a request for one feature.
pub fn decide(
    grants: &Grants,
    request: PermissionRequest<'_>,
    permission: PermissionKind,
) -> PermissionOutcome {
    // A document that belongs to nobody could not even be named in the question.
    let Some(origin) = Origin::parse(request.origin) else {
        return PermissionOutcome::Denied;
    };
    if permission.needs_secure_origin() && !origin.is_secure() {
        return PermissionOutcome::Denied;
    }
    match grants.decision(request.profile, &origin, permission) {
        Some(PermissionDecision::Allow) => return PermissionOutcome::Allowed,
        Some(PermissionDecision::Deny) => return PermissionOutcome::Denied,
        None => {}
    }
    if permission == PermissionKind::MultipleDownloads && request.user_gesture {
        return PermissionOutcome::Allowed;
    }
    if permission.needs_gesture() && !request.user_gesture {
        return PermissionOutcome::Denied;
    }
    PermissionOutcome::Ask
}

/// Rules on features asked together, such as camera and microphone: one refusal refuses all, and
/// one question covers all.
pub fn decide_together(
    grants: &Grants,
    request: PermissionRequest<'_>,
    permissions: &[PermissionKind],
) -> PermissionOutcome {
    let outcomes: Vec<_> = permissions
        .iter()
        .map(|permission| decide(grants, request, *permission))
        .collect();
    if outcomes.is_empty() || outcomes.contains(&PermissionOutcome::Denied) {
        PermissionOutcome::Denied
    } else if outcomes.contains(&PermissionOutcome::Ask) {
        PermissionOutcome::Ask
    } else {
        PermissionOutcome::Allowed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use PermissionOutcome::{Allowed, Ask, Denied};

    const PROFILE: ProfileId = ProfileId(1);
    const SITE: &str = "https://example.com";

    fn click(origin: &str) -> PermissionRequest<'_> {
        PermissionRequest {
            profile: PROFILE,
            origin,
            user_gesture: true,
        }
    }

    fn unprompted(origin: &str) -> PermissionRequest<'_> {
        PermissionRequest {
            user_gesture: false,
            ..click(origin)
        }
    }

    fn grants(entries: &[(PermissionKind, PermissionDecision)]) -> Grants {
        let mut grants = Grants::default();
        for (permission, decision) in entries {
            grants.set(PROFILE, SITE, *permission, *decision).unwrap();
        }
        grants
    }

    #[test]
    fn the_first_request_is_a_question_to_the_user() {
        for permission in PermissionKind::ALL {
            if permission != PermissionKind::MultipleDownloads {
                let outcome = decide(&Grants::default(), click(SITE), permission);
                assert_eq!(outcome, Ask, "{permission:?}");
            }
        }
    }

    #[test]
    fn a_remembered_answer_is_not_asked_again() {
        let grants = grants(&[
            (PermissionKind::Camera, PermissionDecision::Allow),
            (PermissionKind::Geolocation, PermissionDecision::Deny),
        ]);
        let rule = |permission| decide(&grants, unprompted(SITE), permission);
        assert_eq!(rule(PermissionKind::Camera), Allowed);
        assert_eq!(rule(PermissionKind::Geolocation), Denied);
        assert_eq!(rule(PermissionKind::Microphone), Ask);
    }

    #[test]
    fn an_answer_is_valid_neither_for_another_site_nor_for_another_profile() {
        let grants = grants(&[(PermissionKind::Camera, PermissionDecision::Allow)]);
        let subdomain = click("https://sub.example.com");
        let other_profile = PermissionRequest {
            profile: ProfileId(2),
            ..click(SITE)
        };
        for request in [subdomain, other_profile] {
            assert_eq!(decide(&grants, request, PermissionKind::Camera), Ask);
        }
    }

    #[test]
    fn powerful_features_are_refused_to_insecure_sites() {
        let insecure = click("http://example.com");
        for permission in PermissionKind::ALL {
            let outcome = decide(&Grants::default(), insecure, permission);
            assert_eq!(outcome == Denied, permission.needs_secure_origin());
        }
    }

    #[test]
    fn a_grant_does_not_make_an_insecure_site_secure() {
        let mut grants = Grants::default();
        let site = "http://example.com";
        grants
            .set(
                PROFILE,
                site,
                PermissionKind::Camera,
                PermissionDecision::Allow,
            )
            .unwrap();
        assert_eq!(decide(&grants, click(site), PermissionKind::Camera), Denied);
    }

    #[test]
    fn a_site_under_development_on_this_computer_may_ask() {
        for origin in ["http://localhost:3000", "http://127.0.0.1", "http://[::1]"] {
            let outcome = decide(&Grants::default(), click(origin), PermissionKind::Camera);
            assert_eq!(outcome, Ask, "{origin}");
        }
    }

    #[test]
    fn a_page_cannot_nag_before_the_user_interacts() {
        let rule = |permission| decide(&Grants::default(), unprompted(SITE), permission);
        assert_eq!(rule(PermissionKind::Notifications), Denied);
        assert_eq!(rule(PermissionKind::ScreenCapture), Denied);
        assert_eq!(rule(PermissionKind::OpenExternalApp), Denied);
        // A call starts with the page of the meeting, not with a click in it.
        assert_eq!(rule(PermissionKind::Camera), Ask);
    }

    #[test]
    fn downloads_are_questioned_only_when_the_user_did_not_click() {
        let rule = |request| {
            decide(
                &Grants::default(),
                request,
                PermissionKind::MultipleDownloads,
            )
        };
        assert_eq!(rule(click(SITE)), Allowed);
        assert_eq!(rule(unprompted(SITE)), Ask);
    }

    #[test]
    fn a_document_that_belongs_to_nobody_gets_nothing() {
        for origin in ["null", "data:text/html,hi", ""] {
            let outcome = decide(
                &Grants::default(),
                click(origin),
                PermissionKind::PointerLock,
            );
            assert_eq!(outcome, Denied, "{origin}");
        }
    }

    #[test]
    fn features_asked_together_get_the_strictest_answer() {
        use PermissionKind::{Camera, Geolocation, Microphone};
        let grants = grants(&[
            (Camera, PermissionDecision::Allow),
            (Geolocation, PermissionDecision::Deny),
        ]);
        let rule = |permissions: &[_]| decide_together(&grants, click(SITE), permissions);
        assert_eq!(rule(&[Camera]), Allowed);
        assert_eq!(rule(&[Camera, Microphone]), Ask);
        assert_eq!(rule(&[Camera, Microphone, Geolocation]), Denied);
        assert_eq!(rule(&[]), Denied);
    }
}
