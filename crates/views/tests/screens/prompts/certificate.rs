//! A site that cannot prove who it is.

use super::{REQUEST, asked, given, title};
use crate::stage::situations::{ask, in_french, reading};
use crate::support::screen;
use solstice_application::features::prompts::{Answer, PageQuestion};
use solstice_application::ports::engine::CertificateSummary;
use solstice_ui::prelude::Role;
use solstice_ui::testing::{button, role};

/// 1 September 2020, long before the clock of the tests.
const PAST: i64 = 1_598_918_400;

fn doubt(reason: &str, certificate: Option<CertificateSummary>) -> PageQuestion {
    PageQuestion::Certificate {
        request: REQUEST,
        url: "https://bank.example.com/login".into(),
        name: reason.into(),
        certificate,
    }
}

pub(super) fn summary() -> CertificateSummary {
    CertificateSummary {
        subject: "bank.example.com".into(),
        issuer: "Example Trust Services".into(),
        valid_until: PAST,
        fingerprint: vec!["5E"; 32].join(":"),
    }
}

pub(super) fn expired() -> PageQuestion {
    doubt("ERR_CERT_DATE_INVALID", Some(summary()))
}

#[test]
fn the_risk_is_told_before_anything_else() {
    let (screen, _) = asked(expired());
    assert_eq!(title(&screen), "Solstice did not open this page");
    let risk = role(Role::Label).containing("really comes from bank.example.com");
    assert!(screen.exists(risk));
    assert!(screen.exists(role(Role::Label).containing("expired on September 1, 2020")));
}

#[test]
fn each_kind_of_doubt_has_its_words() {
    let expected = [
        ("ERR_CERT_COMMON_NAME_INVALID", "made for another site"),
        (
            "ERR_CERT_AUTHORITY_INVALID",
            "someone your computer does not know",
        ),
        ("ERR_CERT_REVOKED", "cancelled"),
        ("ERR_CERT_WEAK_KEY", "too weak"),
        ("ERR_CERT_DATE_INVALID", "not valid today"),
        ("ERR_CERT_SOMETHING_NEW", "could not be verified"),
    ];
    for (reason, words) in expected {
        let (screen, _) = asked(doubt(reason, None));
        let told = role(Role::Label).containing(words);
        assert!(screen.exists(told), "{reason}");
    }
}

#[test]
fn going_on_takes_one_more_step() {
    let answer = given(expired(), |screen| {
        assert!(!screen.exists(button("Open anyway, without protection")));
        screen.click(button("Details"));
        screen.settle();
        for detail in [
            "Example Trust Services",
            "September 1, 2020",
            "ERR_CERT_DATE_INVALID",
        ] {
            assert!(screen.exists(detail), "{detail}");
        }
        screen.click(button("Open anyway, without protection"));
    });
    assert_eq!(answer, Answer::Accept);
}

#[test]
fn the_page_does_not_show_behind_the_warning() {
    let (screen, _) = asked(expired());
    let warning = screen.bounds(role(Role::AlertDialog));
    let page = screen.frame().surfaces[0].rect;
    assert_eq!(warning, page);
}

#[test]
fn the_first_of_a_month_is_written_as_people_say_it() {
    let (mut browser, tab) = reading();
    browser.arrange(in_french);
    ask(&mut browser, tab, expired());
    let screen = screen(browser);
    let told = role(Role::Label).containing("a expiré le 1er septembre 2020");
    assert!(screen.exists(told));
}
