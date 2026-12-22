use super::checks;
use crate::server::Response;
use crate::session::{Outcome, STORAGE, Session, ensure};
use crate::traces::FORGOTTEN_SITE;
use solstice_application::ports::engine::{EngineEvent, EngineRequest, NetworkPolicy, StorageKind};
use solstice_domain::ids::{ProfileId, TabId};
use solstice_engine::AdblockFilter;
use std::sync::Arc;

checks![
    unwanted_requests_are_not_made_and_are_counted,
    a_site_can_be_exempted_from_filtering,
    tracking_parameters_are_removed,
    unwanted_elements_are_hidden,
    sites_are_told_not_to_track_when_the_user_wants_it,
    cookies_of_third_parties_can_be_refused,
    a_private_page_knows_nothing_of_the_others_and_leaves_nothing,
    data_of_one_site_can_be_cleared,
    all_data_can_be_cleared,
    what_a_framed_site_kept_is_cleared_too,
    a_cleared_site_leaves_no_trace_in_the_files,
];

const PROFILE: ProfileId = ProfileId(1);
const LIST: &[u8] = b"/tracker/*\n*$removeparam=fbclid\n127.0.0.1##.sponsor\n##.banner-ad\n";

/// Filters while `check` runs, with the wishes of the user completed by `wish`.
fn filtered(
    session: &mut Session,
    wish: impl FnOnce(&mut NetworkPolicy),
    check: impl FnOnce(&mut Session) -> Outcome,
) -> Outcome {
    let mut policy = NetworkPolicy {
        block_trackers: true,
        ..NetworkPolicy::default()
    };
    wish(&mut policy);
    // The way of the application: compiled once, then read back from a cache.
    let cache = AdblockFilter::compile([LIST]).to_cache();
    let filter = AdblockFilter::from_cache(&cache).map_err(|error| error.to_string())?;
    session.engine.set_request_filter(Some(Arc::new(filter)));
    session.request(EngineRequest::SetNetworkPolicy(policy));
    let outcome = check(session);
    session.request(EngineRequest::SetNetworkPolicy(NetworkPolicy::default()));
    session.engine.set_request_filter(None);
    outcome
}

const TRACKED: &str = "<script src='/tracker/one.js'></script><img src='/tracker/two.gif'><script>
    fetch('/tracker/three').catch(() => document.title = 'refused')</script>";

fn unwanted_requests_are_not_made_and_are_counted(session: &mut Session) -> Outcome {
    filtered(
        session,
        |_| {},
        |session| {
            let tab = session.show("/tracked", TRACKED)?;
            session.title(tab, "refused")?;
            session.event("three requests to be counted", |event| {
                matches!(event, EngineEvent::RequestBlocked { tab: t, count: 3 } if *t == tab)
                    .then_some(())
            })?;
            let made = ["one.js", "two.gif", "three"]
                .iter()
                .map(|name| session.server.requests(&format!("/tracker/{name}")).len())
                .sum::<usize>();
            ensure!(made == 0, "{made} unwanted requests were made");
            Ok(())
        },
    )
}

fn a_site_can_be_exempted_from_filtering(session: &mut Session) -> Outcome {
    let exempt = |policy: &mut NetworkPolicy| policy.tracker_exceptions = vec!["127.0.0.1".into()];
    filtered(session, exempt, |session| {
        session.publish("/tracker/image.gif", Response::of("image/gif", "GIF89a"));
        let html = "<div class=sponsor id=ad>ad</div><img src='/tracker/image.gif'><script>
            onload = () => document.title = getComputedStyle(ad).display</script>";
        let tab = session.show("/exempted", html)?;
        session.title(tab, "block")?;
        let made = session.server.requests("/tracker/image.gif").len();
        ensure!(made == 1, "{made} requests were made");
        Ok(())
    })
}

fn tracking_parameters_are_removed(session: &mut Session) -> Outcome {
    filtered(
        session,
        |_| {},
        |session| {
            session.publish("/data", Response::of("text/plain", "data"));
            let html = "<script>fetch('/data?fbclid=42&page=2').then(() => document.title = 'ok')</script>";
            let tab = session.show("/parameters", html)?;
            session.title(tab, "ok")?;
            let queries: Vec<String> = session
                .server
                .requests("/data")
                .iter()
                .map(|request| request.query.clone())
                .collect();
            ensure!(queries == ["page=2"], "asked for {queries:?}");
            Ok(())
        },
    )
}

fn unwanted_elements_are_hidden(session: &mut Session) -> Outcome {
    filtered(
        session,
        |_| {},
        |session| {
            // One is named by a rule of this site, one by a rule for all, one arrives late.
            let html = "<div class=sponsor>a</div><div class=banner-ad>b</div><p>c</p><script>
            setTimeout(() => document.body.insertAdjacentHTML('beforeend',
                '<section><div class=banner-ad>d</div></section>'), 60);
            setInterval(() => document.title = [...document.querySelectorAll('div, p')]
                .map(it => getComputedStyle(it).display).join(' '), 20)</script>";
            let tab = session.show("/adverts", html)?;
            session.title(tab, "none none block none")
        },
    )
}

const SIGNALS: &str =
    "<script>document.title = `signal ${navigator.globalPrivacyControl}`</script>";

fn sites_are_told_not_to_track_when_the_user_wants_it(session: &mut Session) -> Outcome {
    let told = |session: &Session, path: &str| -> Option<(Option<String>, Option<String>)> {
        let request = session.server.requests(path).pop()?;
        let header = |name| request.header(name).map(str::to_owned);
        Some((header("sec-gpc"), header("dnt")))
    };
    let tab = session.show("/untold", SIGNALS)?;
    session.title(tab, "signal undefined")?;
    let silence = told(session, "/untold");
    ensure!(silence == Some((None, None)), "sites were told {silence:?}");
    filtered(
        session,
        |policy| policy.global_privacy_control = true,
        |session| {
            let tab = session.show("/told", SIGNALS)?;
            session.title(tab, "signal true")?;
            let signals = told(session, "/told");
            let expected = Some((Some("1".to_owned()), Some("1".to_owned())));
            ensure!(signals == expected, "sites were told {signals:?}");
            Ok(())
        },
    )
}

/// Whether a cookie set by another site comes back to it.
fn third_party_is_remembered(session: &mut Session, name: &str) -> Result<bool, String> {
    let (set, seen) = (format!("/{name}-set"), format!("/{name}-seen"));
    let cookie = format!("{name}=1; SameSite=None; Secure; Path=/");
    session.publish(
        &set,
        Response::of("image/gif", "GIF89a").with("Set-Cookie", &cookie),
    );
    session.publish(&seen, Response::of("image/gif", "GIF89a"));
    let (set, asked) = (
        session.server.address("localhost", &set),
        session.server.address("localhost", &seen),
    );
    session.server.page(&format!("/{name}"), &format!("<script>
        const load = url => new Promise(done => Object.assign(new Image(), {{ onload: done, onerror: done, src: url }}));
        load('{set}').then(() => load('{asked}')).then(() => document.title = 'done')</script>"));
    let url = session.server.address("shop.test", &format!("/{name}"));
    let tab = session.open(&url);
    session.title(tab, "done")?;
    let request = session
        .server
        .requests(&seen)
        .pop()
        .ok_or("the image was not asked for")?;
    Ok(request
        .header("cookie")
        .is_some_and(|cookies| cookies.contains(name)))
}

fn cookies_of_third_parties_can_be_refused(session: &mut Session) -> Outcome {
    ensure!(
        third_party_is_remembered(session, "allowed")?,
        "a cookie was lost without a reason"
    );
    filtered(
        session,
        |policy| policy.block_third_party_cookies = true,
        |session| {
            ensure!(
                !third_party_is_remembered(session, "refused")?,
                "a third party left a cookie"
            );
            Ok(())
        },
    )
}

const REMEMBER: &str = "<script>const had = [document.cookie, localStorage.kept];
    document.cookie = 'kept=1; max-age=9999'; localStorage.kept = 1;
    document.title = `had ${had}`</script>";

fn memory(session: &mut Session, storage: StorageKind) -> Result<(TabId, String), String> {
    memory_of(session, "127.0.0.1", storage)
}

fn memory_of(
    session: &mut Session,
    host: &str,
    storage: StorageKind,
) -> Result<(TabId, String), String> {
    session.server.page("/remember", REMEMBER);
    let url = session.server.address(host, "/remember");
    let tab = session.open_in(&url, storage);
    Ok((tab, session.report(tab, "had ")?))
}

fn a_private_page_knows_nothing_of_the_others_and_leaves_nothing(session: &mut Session) -> Outcome {
    let private = StorageKind::Ephemeral(PROFILE);
    memory(session, STORAGE)?;
    let (_, kept) = memory(session, STORAGE)?;
    ensure!(kept.contains("kept=1"), "an ordinary page forgot: {kept}");
    let (first, unknown) = memory(session, private)?;
    ensure!(unknown == ",", "a private page knew {unknown}");
    let (second, shared) = memory(session, private)?;
    ensure!(shared == "kept=1,1", "private pages do not share: {shared}");
    for tab in [first, second] {
        session.request(EngineRequest::Close { tab });
        session.event("a private page to close", |event| {
            matches!(event, EngineEvent::Closed { tab: t } if *t == tab).then_some(())
        })?;
    }
    let (_, later) = memory(session, private)?;
    ensure!(later == ",", "a private page left {later}");
    let (_, other) = memory(session, StorageKind::Persistent(ProfileId(2)))?;
    ensure!(other == ",", "another profile knew {other}");
    Ok(())
}

fn clear(session: &mut Session, origin: Option<String>) {
    let (profile, cookies, cache) = (PROFILE, true, true);
    session.request(EngineRequest::ClearData {
        profile,
        origin,
        cookies,
        cache,
    });
}

/// Opens the page again and again until it finds nothing.
fn forgets(session: &mut Session, host: &str) -> Outcome {
    for _ in 0..20 {
        // Not the page that remembers: looking must not write.
        session.server.page(
            "/look",
            "<script>document.title =
            `had ${[document.cookie, localStorage.kept]}`</script>",
        );
        let url = session.server.address(host, "/look");
        let tab = session.open(&url);
        if session.report(tab, "had ")? == "," {
            return Ok(());
        }
    }
    Err(format!("{host} still remembers"))
}

fn data_of_one_site_can_be_cleared(session: &mut Session) -> Outcome {
    memory(session, STORAGE)?;
    memory_of(session, "localhost", STORAGE)?;
    let origin = session.server.origin();
    clear(session, Some(origin));
    forgets(session, "127.0.0.1")?;
    let (_, other) = memory_of(session, "localhost", STORAGE)?;
    // Other checks leave cookies there too.
    ensure!(
        other.contains("kept=1"),
        "another site lost its cookies: {other}"
    );
    ensure!(
        other.ends_with(",1"),
        "another site lost its storage: {other}"
    );
    Ok(())
}

fn all_data_can_be_cleared(session: &mut Session) -> Outcome {
    memory(session, STORAGE)?;
    memory_of(session, "localhost", STORAGE)?;
    clear(session, None);
    forgets(session, "127.0.0.1")?;
    forgets(session, "localhost")
}

/// The files themselves are looked at once Chromium stopped: see [`crate::traces`].
/// Chromium keeps what a site stores inside another one apart from what it stores as itself.
fn what_a_framed_site_kept_is_cleared_too(session: &mut Session) -> Outcome {
    session.server.page(
        "/framed-memory",
        "<script>const had = localStorage.framed; localStorage.framed = 1;
        parent.postMessage(`framed ${had}`, '*')</script>",
    );
    let frame = session.server.address("localhost", "/framed-memory");
    let html = format!(
        "<script>onmessage = event => document.title = event.data</script>
        <iframe src='{frame}'></iframe>"
    );
    let look = |session: &mut Session| {
        let tab = session.show("/frames-a-memory", &html)?;
        session.report(tab, "framed ")
    };
    look(session)?;
    let kept = look(session)?;
    ensure!(kept == "1", "the frame kept nothing: {kept}");
    clear(session, None);
    for _ in 0..20 {
        // Looking writes again, so only the first look after the clearing tells.
        if look(session)? == "undefined" {
            return Ok(());
        }
    }
    Err("a framed site still remembers".into())
}

fn a_cleared_site_leaves_no_trace_in_the_files(session: &mut Session) -> Outcome {
    let html = "<h1>Press</h1><script>
        document.cookie = 'kept=1; max-age=9999';
        localStorage.kept = 1;
        const database = indexedDB.open('kept');
        database.onupgradeneeded = () => database.result.createObjectStore('kept');
        database.onsuccess = () => document.title = 'kept';
        onclick = () => document.title = 'pressed';</script>";
    let path = "/forgotten";
    session.prepare(path, html);
    let url = session.server.address(FORGOTTEN_SITE, path);
    let tab = session.show_address(&url, path)?;
    session.title(tab, "kept")?;
    session.click(tab, 200.0, 200.0);
    session.title(tab, "pressed")?;
    session.request(EngineRequest::Close { tab });
    session.event("the page to close", |event| {
        matches!(event, EngineEvent::Closed { tab: t } if *t == tab).then_some(())
    })?;
    clear(session, None);
    forgets(session, "127.0.0.1")
}
