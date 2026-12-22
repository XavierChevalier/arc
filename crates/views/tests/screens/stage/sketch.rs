//! TEMPORARY: pictures to look at.
use super::situations::*;
use crate::support::{draw, screen};
use solstice_application::Command;
use solstice_application::features::browsing::PageMenu;
use solstice_application::features::media::MiniPlayer;
use solstice_application::features::prompts::PageQuestion;
use solstice_application::features::switcher::Switcher;
use solstice_application::features::toasts::{Message, Offer, Problem, Toast};
use solstice_application::ports::engine::*;
use solstice_application::state::{Confirmation, Overlay, Question, WindowKind};
use solstice_domain::ids::ToastId;
use solstice_domain::layout::Corner;
use solstice_domain::page::*;
use solstice_domain::permissions::*;
use solstice_domain::workspace::SplitSide;
use solstice_testkit::browser::Browser;
use solstice_ui::testing::Query;

type Scene = (&'static str, fn() -> Browser, Option<fn() -> Query>);

fn menu(browser: &mut Browser, tab: solstice_domain::ids::TabId, target: ContextTarget) {
    on_window(browser, |w| w.page_menu = Some(PageMenu { tab, target }));
}

fn scenes() -> Vec<Scene> {
    vec![
        ("vacant", || Browser::new(), None),
        (
            "page",
            || {
                let (mut b, t) = reading();
                on_page(&mut b, t, |p| {
                    p.loading = true;
                    p.progress = 0.5;
                    p.hovered_link = Some("https://example.com/a/very/long/path/that/never/ends/and/goes/on/and/on/for/a/while/until/it/is/cut?with=query&and=more".into());
                });
                b
            },
            None,
        ),
        ("split", || two_panes().0, None),
        (
            "split-hover",
            || two_panes().0,
            Some(|| solstice_ui::testing::key("notch")),
        ),
        (
            "stack",
            || {
                split(
                    SplitSide::Bottom,
                    &[
                        (STORY, "Lisbon"),
                        ("https://b.example/", "Two"),
                        ("https://c.example/", "Three"),
                    ],
                )
                .0
            },
            None,
        ),
        (
            "toolbar",
            || {
                let (mut b, t) = reading();
                b.arrange(|s| s.settings.show_toolbar = true);
                on_page(&mut b, t, |p| p.can_go_back = true);
                b
            },
            None,
        ),
        (
            "find",
            || {
                let (mut b, t) = reading();
                on_page(&mut b, t, |p| {
                    p.find = Some(FindState {
                        query: "tram".into(),
                        current: 3,
                        total: 12,
                        ..Default::default()
                    })
                });
                b
            },
            None,
        ),
        (
            "find-none",
            || {
                let (mut b, t) = reading();
                on_page(&mut b, t, |p| {
                    p.find = Some(FindState {
                        query: "zeppelin".into(),
                        current: 0,
                        total: 0,
                        ..Default::default()
                    })
                });
                b
            },
            None,
        ),
        (
            "menu-page",
            || {
                let (mut b, t) = reading();
                menu(
                    &mut b,
                    t,
                    ContextTarget {
                        position: solstice_domain::geometry::Point::new(200.0, 100.0),
                        ..Default::default()
                    },
                );
                b
            },
            None,
        ),
        (
            "menu-link",
            || {
                let (mut b, t) = reading();
                menu(
                    &mut b,
                    t,
                    ContextTarget {
                        position: solstice_domain::geometry::Point::new(200.0, 100.0),
                        link: Some("https://example.org/".into()),
                        image: Some("https://example.org/a.png".into()),
                        selection: Some(
                            "the yellow tram number twenty eight climbs the hill".into(),
                        ),
                        ..Default::default()
                    },
                );
                b
            },
            None,
        ),
        (
            "preview",
            || {
                let (mut b, _) = reading();
                preview(
                    &mut b,
                    "https://recipes.example/pasteis",
                    "Pastéis de nata, the slow way",
                );
                b
            },
            None,
        ),
        (
            "error",
            || {
                let (mut b, t) = reading();
                on_page(&mut b, t, |p| {
                    p.error = Some(PageError {
                        code: -105,
                        name: "ERR_NAME_NOT_RESOLVED".into(),
                        url: STORY.into(),
                    })
                });
                b
            },
            None,
        ),
        (
            "crashed",
            || {
                let (mut b, t) = reading();
                on_page(&mut b, t, |p| p.crashed = true);
                b
            },
            None,
        ),
        (
            "permission",
            || {
                let (mut b, t) = reading();
                ask(
                    &mut b,
                    t,
                    PageQuestion::Permission {
                        request: RequestId(1),
                        origin: "https://meet.example.com".into(),
                        permissions: vec![PermissionKind::Camera, PermissionKind::Microphone],
                    },
                );
                b
            },
            None,
        ),
        (
            "sign-in",
            || {
                let (mut b, _) = reading();
                let t = open(&mut b, "http://router.example.com/", "Router");
                ask(
                    &mut b,
                    t,
                    PageQuestion::Authentication {
                        request: RequestId(1),
                        host: "router.example.com".into(),
                        realm: "Solstice needs your password".into(),
                        proxy: false,
                    },
                );
                b
            },
            None,
        ),
        (
            "certificate",
            || {
                let (mut b, t) = reading();
                ask(
                    &mut b,
                    t,
                    PageQuestion::Certificate {
                        request: RequestId(1),
                        url: "https://bank.example.com/login".into(),
                        name: "ERR_CERT_DATE_INVALID".into(),
                        certificate: Some(CertificateSummary {
                            subject: "bank.example.com".into(),
                            issuer: "Example Trust Services".into(),
                            valid_until: 1_600_000_000,
                            fingerprint: vec!["AB"; 32].join(":"),
                        }),
                    },
                );
                b
            },
            None,
        ),
        (
            "alert",
            || {
                let (mut b, t) = reading();
                ask(&mut b, t, PageQuestion::Dialog { request: RequestId(1), kind: DialogKind::Prompt, origin: "https://example.com".into(), message: "What is your name?\n\n\n\nWe will only use it to greet you, and to write a very long sentence that goes over several lines so that it wraps.".into(), default_text: "Ada".into() });
                b
            },
            None,
        ),
        (
            "leave",
            || {
                let (mut b, t) = reading();
                ask(
                    &mut b,
                    t,
                    PageQuestion::LeavePage {
                        request: RequestId(1),
                        closing: false,
                    },
                );
                b
            },
            None,
        ),
        (
            "password",
            || {
                let (mut b, t) = reading();
                ask(
                    &mut b,
                    t,
                    PageQuestion::SavePassword {
                        origin: "https://example.com".into(),
                        username: "ada@example.com".into(),
                        password: Secret::new("x"),
                        update: false,
                    },
                );
                b
            },
            None,
        ),
        (
            "application",
            || {
                let (mut b, t) = reading();
                ask(
                    &mut b,
                    t,
                    PageQuestion::OpenApplication {
                        url: "mailto:ada@example.com?subject=Hello".into(),
                    },
                );
                b
            },
            None,
        ),
        (
            "file",
            || {
                let (mut b, t) = reading();
                ask(
                    &mut b,
                    t,
                    PageQuestion::DangerousDownload {
                        download: solstice_domain::ids::DownloadId(1),
                        file_name:
                            "holiday photos from the summer of twenty twenty five in Lisbon.jpg.exe"
                                .into(),
                    },
                );
                b
            },
            None,
        ),
        (
            "switcher",
            || {
                let mut b = Browser::new();
                let mut tabs = vec![];
                for (i, t) in [
                    "Lisbon",
                    "A very long title that does not fit",
                    "Trams",
                    "Notes",
                    "Weather",
                    "Music",
                    "News",
                ]
                .iter()
                .enumerate()
                {
                    tabs.push(open(&mut b, &format!("https://site{i}.example/"), t));
                }
                overlay(&mut b, Overlay::Switcher(Switcher { tabs, selected: 1 }));
                b
            },
            None,
        ),
        (
            "player",
            || {
                let (mut b, t) = reading();
                let _ = open(&mut b, "https://other.example/", "Other");
                on_page(&mut b, t, |p| {
                    p.media = Some(MediaState {
                        playing: true,
                        title: "A walk in Alfama".into(),
                        has_video: true,
                        ..Default::default()
                    })
                });
                let w = b.window_id();
                b.arrange(|s| {
                    s.mini_player = Some(MiniPlayer {
                        tab: t,
                        window: w,
                        corner: Corner::BottomRight,
                        width: 320.0,
                    })
                });
                b
            },
            Some(|| solstice_ui::testing::button("Pause")),
        ),
        (
            "site",
            || {
                let (mut b, t) = reading();
                on_page(&mut b, t, |p| p.blocked_requests = 14);
                b.arrange(|s| {
                    let w = s.window(s.front_window().unwrap()).unwrap();
                    let p = s.active_profile(w).unwrap();
                    s.grants
                        .set(p, STORY, PermissionKind::Camera, PermissionDecision::Allow)
                        .unwrap();
                    s.grants
                        .set(
                            p,
                            STORY,
                            PermissionKind::Notifications,
                            PermissionDecision::Deny,
                        )
                        .unwrap();
                });
                overlay(&mut b, Overlay::SitePanel);
                b
            },
            None,
        ),
        (
            "confirm",
            || {
                let (mut b, _) = reading();
                overlay(
                    &mut b,
                    Overlay::Confirm(Box::new(Confirmation {
                        question: Question::DeleteSpace {
                            name: "Work".into(),
                            tabs: 12,
                        },
                        command: Command::Dismiss,
                    })),
                );
                b
            },
            None,
        ),
        (
            "toasts",
            || {
                let (mut b, _) = reading();
                on_window(&mut b, |w| {
                    w.toasts = vec![
                        Toast {
                            id: ToastId(1),
                            message: Message::AddressCopied,
                            offer: None,
                        },
                        Toast {
                            id: ToastId(2),
                            message: Message::TabsArchived(4),
                            offer: Some((Offer::Undo, Command::Dismiss)),
                        },
                        Toast {
                            id: ToastId(3),
                            message: Message::Problem(Problem::VaultLocked),
                            offer: Some((Offer::Retry, Command::Dismiss)),
                        },
                    ]
                });
                b
            },
            None,
        ),
        (
            "mini",
            || {
                let (mut b, t) = reading();
                on_window(&mut b, |w| {
                    w.kind = WindowKind::Mini;
                    w.mini_tab = Some(t);
                });
                b
            },
            None,
        ),
    ]
}

#[test]
#[ignore]
fn sketch() {
    let wanted = std::env::var("SKETCH").unwrap_or_default();
    let manner = std::env::var("MANNER").unwrap_or_default();
    let scale: f32 = std::env::var("SCALE").map_or(1.0, |s| s.parse().unwrap());
    let out = std::path::PathBuf::from(std::env::var("OUT").unwrap());
    for (name, make, hover) in scenes() {
        if !wanted.is_empty() && !wanted.split(',').any(|w| w == name) {
            continue;
        }
        let mut browser = make();
        if manner.contains("fr") {
            browser.arrange(in_french);
        }
        if manner.contains("dark") {
            browser.arrange(in_the_dark);
        }
        let pages = browser.engine().open_pages();
        let fonts = solstice_ui::Fonts::embedded();
        let mut screen = crate::support::screen_with(fonts.clone(), browser).scale(scale);
        screen.advance(900.0);
        if let Some(query) = hover {
            let first = screen
                .find_all(query())
                .into_iter()
                .next()
                .map(|f| f.bounds);
            if let Some(r) = first {
                screen.move_pointer(r.x + r.width / 2.0, r.y + r.height / 2.0);
            }
            screen.advance(900.0);
            let first = screen
                .find_all(query())
                .into_iter()
                .next()
                .map(|f| f.bounds);
            if let Some(r) = first {
                screen.move_pointer(r.x + r.width / 2.0, r.y + r.height / 2.0);
            }
            screen.advance(900.0);
        }
        let _ = screen_unused;
        draw(&screen, &fonts, &pages, scale)
            .save(out.join(format!("{name}{manner}.png")))
            .unwrap();
    }
}
#[allow(dead_code)]
fn screen_unused(b: Browser) {
    let _ = screen(b);
}
