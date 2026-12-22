//! Command line of Chromium: how it draws, and everything it must not do behind the user's back.

use crate::devtools::INTERCEPTED;
use crate::engine::options::{Display, EngineOptions, Graphics};

pub(crate) type Switch = (String, Option<String>);

/// Services that contact a server on their own, or that this browser replaces.
const QUIET: &[&str] = &[
    "disable-background-networking",
    "disable-breakpad",
    // The application asks for the names and passwords of protected pages.
    "disable-chrome-login-prompt",
    "disable-client-side-phishing-detection",
    "disable-component-extensions-with-background-pages",
    "disable-component-update",
    "disable-crash-reporter",
    "disable-default-apps",
    "disable-domain-reliability",
    "disable-field-trial-config",
    // Windows opened without a click are reported, not swallowed: the application decides, and
    // none is created by Chromium in the meantime.
    "disable-popup-blocking",
    "disable-search-engine-choice-screen",
    "disable-sync",
    "disable-variations-safe-mode",
    "metrics-recording-only",
    "no-default-browser-check",
    "no-first-run",
    "no-pings",
    "no-service-autorun",
];

/// Chromium asks Google which accounts are signed in, even when it has no accounts of its own.
/// This changes nothing for sites, not even for Google's.
const ACCOUNT_SERVICES: &[&str] = &[
    "gaia-url",
    "google-apis-url",
    "lso-url",
    "oauth-account-manager-url",
];
/// Nobody is there, and Chromium refuses to connect to this port anyway.
const NOWHERE: &str = "https://0.0.0.0:1";

/// The storage of sites in databases that overwrite what is deleted. The ones Chromium uses
/// otherwise keep it in their journals for a while.
const ENABLED_FEATURES: &[&str] = &["DomStorageSqlite", "DomStorageSqliteNewDatabases"];

const DISABLED_FEATURES: &[&str] = &[
    "AimEnabled",
    "AsyncDns",
    "AutofillServerCommunication",
    "CertificateTransparencyComponentUpdater",
    "DialMediaRouteProvider",
    "DnsOverHttpsUpgrade",
    "GlobalMediaControls",
    "HardwareMediaKeyHandling",
    "InterestFeedContentSuggestions",
    "LensOverlay",
    // Shows its dialog without asking whether we have one.
    "LinuxXdgPrintPortal",
    "MediaRouter",
    "NetworkTimeServiceQuerying",
    "OptimizationGuideModelDownloading",
    "OptimizationHints",
    "OptimizationHintsFetching",
    "OptimizationTargetPrediction",
    "PreconnectToSearch",
    "Prerender2",
    "SegmentationPlatform",
    "Translate",
];

/// Functions of web pages whose first use downloads a model or a component from Google. Without
/// them sites see that the browser cannot do it, and do it themselves.
const DISABLED_WEB_FEATURES: &[&str] = &[
    "AIClassifierAPI",
    "AIEmbeddingsAPI",
    "AIPromptAPI",
    "AIProofreadingAPI",
    "AIRewriterAPI",
    "AISummarizationAPI",
    "AIWriterAPI",
    "LanguageDetectionAPI",
    "OnDeviceWebSpeechAvailable",
    "TranslationAPI",
];

/// macOS has a spell checker. Elsewhere Chromium would download its dictionaries from Google.
pub(crate) const SPELLING: bool = cfg!(target_os = "macos");

/// Switches that carry a list: several values are joined instead of replaced.
pub(crate) fn is_list(name: &str) -> bool {
    matches!(
        name,
        "disable-features" | "enable-features" | "disable-blink-features" | "enable-blink-features"
    )
}

pub(crate) fn switches(options: &EngineOptions) -> Vec<Switch> {
    let mut switches: Vec<Switch> = QUIET
        .iter()
        .map(|name| ((*name).to_owned(), None))
        .collect();
    let mut set = |name: &str, value: Option<&str>| {
        switches.push((name.to_owned(), value.map(str::to_owned)));
    };
    set("disable-features", Some(&DISABLED_FEATURES.join(",")));
    set("enable-features", Some(&ENABLED_FEATURES.join(",")));
    set("lang", Some(&options.locale));
    set("allow-browser-signin", Some("false"));
    for service in ACCOUNT_SERVICES {
        set(service, Some(NOWHERE));
    }
    if !SPELLING {
        set("disable-spell-checking", None);
    }
    // Whatever else would fetch a component on demand finds nobody.
    set("component-updater", Some(&format!("url-source={NOWHERE}")));
    set(
        "disable-blink-features",
        Some(&DISABLED_WEB_FEATURES.join(",")),
    );
    if INTERCEPTED {
        set("disable-blink-features", Some("FileSystemAccessLocal"));
    }
    // Sound without a gesture is what users complain about, not what they expect.
    set("autoplay-policy", Some("document-user-activation-required"));
    // Said in every case: left to itself, Chromium follows the kind of the session.
    match options.display {
        Display::None => set("ozone-platform", Some("headless")),
        Display::System if cfg!(target_os = "linux") => set("ozone-platform", Some("x11")),
        Display::Wayland => set("ozone-platform", Some("wayland")),
        Display::System => {}
    }
    if cfg!(target_os = "linux") && options.display != Display::None {
        // Without GTK, whose dialogs would open next to ours: the interface is drawn elsewhere.
        set("ui-toolkit", Some("fallback"));
    }
    if options.graphics == Graphics::Software {
        set("disable-gpu", None);
        set("disable-gpu-compositing", None);
        set("enable-unsafe-swiftshader", None);
    }
    for (name, value) in &options.extra_switches {
        set(name, value.as_deref());
    }
    switches
}

/// Adds `value` to a list that is already on the command line.
pub(crate) fn join(existing: &str, value: &str) -> String {
    match (existing, value) {
        ("", only) | (only, "") => only.to_owned(),
        (existing, value) => format!("{existing},{value}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::options::Wake;

    fn options() -> EngineOptions {
        EngineOptions::new("/tmp/data", Wake::new(|_| {}))
    }

    fn has(options: &EngineOptions, name: &str) -> bool {
        switches(options).iter().any(|(switch, _)| switch == name)
    }

    #[test]
    fn the_sandbox_and_site_isolation_are_never_touched_by_default() {
        for forbidden in [
            "no-sandbox",
            "disable-web-security",
            "disable-site-isolation-trials",
            "allow-file-access-from-files",
            "remote-debugging-port",
            "ignore-certificate-errors",
        ] {
            assert!(!has(&options(), forbidden), "{forbidden}");
        }
    }

    #[test]
    fn software_drawing_and_the_absence_of_a_display_are_choices() {
        assert!(!has(&options(), "disable-gpu"));
        let bare = EngineOptions {
            graphics: Graphics::Software,
            display: Display::None,
            ..options()
        };
        assert!(has(&bare, "disable-gpu"));
        assert!(switches(&bare).contains(&("ozone-platform".into(), Some("headless".into()))));
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn the_display_server_is_never_left_to_the_kind_of_the_session() {
        for (display, name) in [
            (Display::System, "x11"),
            (Display::Wayland, "wayland"),
            (Display::None, "headless"),
        ] {
            let options = EngineOptions {
                display,
                ..options()
            };
            let wanted = ("ozone-platform".to_owned(), Some(name.to_owned()));
            assert!(switches(&options).contains(&wanted), "{display:?}");
        }
    }

    #[test]
    fn the_caller_has_the_last_word() {
        let more = vec![(
            "autoplay-policy".to_owned(),
            Some("no-user-gesture-required".to_owned()),
        )];
        let options = EngineOptions {
            extra_switches: more.clone(),
            ..options()
        };
        assert_eq!(switches(&options).last(), more.last());
    }

    #[test]
    fn lists_of_features_add_up() {
        assert!(is_list("disable-features"));
        assert_eq!(join("A,B", "C"), "A,B,C");
        assert_eq!(join("", "C"), "C");
    }
}
