//! What pages are not allowed to load.
//!
//! A short list of our own works from the first page on. Public lists complete it: they are
//! downloaded now and then, compiled on a thread, and kept compiled for the next launch.

use crate::workers::{Answer, Answers};
use solstice_application::ports::storage::{CachedFile, FileCache};
use solstice_application::ports::system::{AskId, FetchError, FetchPurpose, FetchRequest, Fetched};
use solstice_domain::time::{DAY, HOUR, Timestamp};
use solstice_engine::{AdblockFilter, RequestFilter};
use solstice_storage::{Background, DiskCache};
use std::collections::HashMap;
use std::io;
use std::sync::Arc;

const BUILT_IN: &[u8] = include_bytes!("built_in.txt");

struct List {
    /// In the cache.
    name: &'static str,
    url: &'static str,
}

const LISTS: [List; 2] = [
    List {
        name: "easylist.txt",
        url: "https://easylist.to/easylist/easylist.txt",
    },
    List {
        name: "easyprivacy.txt",
        url: "https://easylist.to/easylist/easyprivacy.txt",
    },
];

/// The lists compiled together. Another version of the program compiles them again.
const COMPILED: &str = concat!("filters-", env!("CARGO_PKG_VERSION"), ".bin");
/// What the authors of the lists ask for.
const LIST_LIFE: i64 = 4 * DAY;
/// How often to look at the age of the lists, and to try again after a failure.
const CHECK_EVERY: i64 = HOUR;

#[derive(Debug)]
pub(crate) enum FilterNews {
    Ready(Arc<dyn RequestFilter>),
    /// These lists are missing or old.
    Due(Vec<&'static str>),
}

/// The files, and what was already done with them.
#[derive(Debug)]
struct Library {
    cache: DiskCache,
    is_loaded: bool,
}

#[derive(Debug)]
pub(crate) struct Filters {
    thread: Background<Library>,
    answers: Answers,
    downloads: HashMap<AskId, &'static str>,
    checked: Option<Timestamp>,
}

impl Filters {
    pub(crate) fn new(cache: DiskCache, answers: Answers) -> io::Result<Self> {
        let library = Library {
            cache,
            is_loaded: false,
        };
        Ok(Self {
            thread: Background::spawn("filters", library)?,
            answers,
            downloads: HashMap::new(),
            checked: None,
        })
    }

    /// The filter to start with.
    pub(crate) fn built_in() -> Arc<dyn RequestFilter> {
        Arc::new(AdblockFilter::compile([BUILT_IN]))
    }

    /// Looks at the lists if it was not done lately.
    pub(crate) fn check(&mut self, now: Timestamp) {
        if self
            .checked
            .is_none_or(|checked| now.since(checked) >= CHECK_EVERY)
        {
            self.refresh(now);
        }
    }

    pub(crate) fn refresh(&mut self, now: Timestamp) {
        self.checked = Some(now);
        let answers = self.answers.clone();
        self.thread.submit(move |library| {
            if !library.is_loaded
                && let Some(filter) = library.load()
            {
                answers.send(Answer::Filter(FilterNews::Ready(filter)));
            }
            let due = library.due(now);
            if !due.is_empty() {
                answers.send(Answer::Filter(FilterNews::Due(due)));
            }
        });
    }

    /// The request that downloads a list, unless it is on its way.
    pub(crate) fn download(&mut self, ask: AskId, name: &'static str) -> Option<FetchRequest> {
        let list = LISTS.iter().find(|list| list.name == name)?;
        if self.downloads.values().any(|other| *other == name) {
            return None;
        }
        self.downloads.insert(ask, name);
        Some(FetchRequest {
            url: list.url.into(),
            purpose: FetchPurpose::FilterList,
            from_page: None,
        })
    }

    /// Takes the answer to a [`Self::download`]; `false` if it was about something else.
    pub(crate) fn downloaded(
        &mut self,
        ask: AskId,
        result: &Result<Fetched, FetchError>,
        now: Timestamp,
    ) -> bool {
        let Some(name) = self.downloads.remove(&ask) else {
            return false;
        };
        match result {
            Ok(fetched) if is_list(&fetched.bytes) => {
                let bytes = fetched.bytes.clone();
                self.thread
                    .submit(move |library| library.keep(name, &bytes, now));
            }
            Ok(_) => tracing::warn!(name, "this is not a list of filters"),
            Err(error) => tracing::warn!(name, %error, "a list of filters was not downloaded"),
        }
        // Compiling is long: better once, with everything that came.
        if self.downloads.is_empty() {
            let answers = self.answers.clone();
            self.thread.submit(move |library| {
                if let Some(filter) = library.load() {
                    answers.send(Answer::Filter(FilterNews::Ready(filter)));
                }
            });
        }
        true
    }
}

impl Library {
    fn read(&self, name: &str) -> Option<CachedFile> {
        let file = self.cache.read(name);
        file.inspect_err(|error| tracing::warn!(%error, "the lists of filters cannot be read"))
            .ok()
            .flatten()
    }

    fn keep(&self, name: &str, bytes: &[u8], now: Timestamp) {
        if let Err(error) = self.cache.write(name, bytes, now) {
            tracing::warn!(%error, "a list of filters was not kept");
        }
    }

    fn due(&self, now: Timestamp) -> Vec<&'static str> {
        let is_old = |list: &&List| {
            self.read(list.name)
                .is_none_or(|file| now.since(file.stored_at) >= LIST_LIFE)
        };
        LISTS.iter().filter(is_old).map(|list| list.name).collect()
    }

    /// The filter made of every list on this computer; `None` when there is only ours.
    fn load(&mut self) -> Option<Arc<dyn RequestFilter>> {
        let files: Vec<_> = LISTS
            .iter()
            .filter_map(|list| self.read(list.name))
            .collect();
        let newest = files.iter().map(|file| file.stored_at).max()?;
        self.is_loaded = true;
        let compiled = self
            .read(COMPILED)
            .filter(|compiled| compiled.stored_at >= newest)
            .and_then(|compiled| AdblockFilter::from_cache(&compiled.bytes).ok());
        if let Some(filter) = compiled {
            return Some(Arc::new(filter));
        }
        let lists = files.iter().map(|file| file.bytes.as_slice());
        let filter = AdblockFilter::compile([BUILT_IN].into_iter().chain(lists));
        self.keep(COMPILED, &filter.to_cache(), newest);
        Some(Arc::new(filter))
    }
}

/// A public network may answer any address with its own page.
fn is_list(bytes: &[u8]) -> bool {
    let beginning = &bytes[..bytes.len().min(256)];
    let beginning = String::from_utf8_lossy(beginning);
    let beginning = beginning.trim_start_matches('\u{feff}').trim_start();
    beginning.starts_with("[Adblock") || beginning.starts_with('!')
}

#[cfg(test)]
mod tests {
    use super::*;
    use solstice_engine::{FilterRequest, Judgement, ResourceKind};
    use std::sync::mpsc::Receiver;
    use tempfile::TempDir;

    const NOW: Timestamp = Timestamp(1_800_000_000_000);
    const LIST: &[u8] = b"[Adblock Plus 2.0]\n||public-list.test^\n";

    struct Setup {
        directory: TempDir,
        filters: Filters,
        answers: Receiver<Answer>,
    }

    impl Setup {
        fn new() -> Self {
            Self::on(tempfile::tempdir().unwrap())
        }

        fn on(directory: TempDir) -> Self {
            let (answers, receiver) = Answers::new(Arc::new(|| {}));
            let cache = DiskCache::open(directory.path()).unwrap();
            Self {
                filters: Filters::new(cache, answers).unwrap(),
                answers: receiver,
                directory,
            }
        }

        /// Everything the thread said about its last jobs.
        fn news(&self) -> Vec<FilterNews> {
            self.filters.thread.flush();
            let news = self.answers.try_iter();
            news.map(|answer| match answer {
                Answer::Filter(news) => news,
                other => panic!("unexpected answer: {other:?}"),
            })
            .collect()
        }

        fn download(&mut self, now: Timestamp, answers: [Result<&[u8], FetchError>; 2]) {
            for (number, list) in LISTS.iter().enumerate() {
                let ask = AskId(number as u64);
                self.filters.download(ask, list.name).unwrap();
            }
            for (number, answer) in answers.into_iter().enumerate() {
                let result = answer.map(|bytes| Fetched {
                    url: String::new(),
                    mime_type: String::new(),
                    bytes: bytes.into(),
                });
                assert!(self.filters.downloaded(AskId(number as u64), &result, now));
            }
        }
    }

    fn blocks(filter: &Arc<dyn RequestFilter>, url: &str) -> bool {
        let request = FilterRequest {
            url,
            document: "https://news.test/",
            method: "GET",
            kind: ResourceKind::Script,
        };
        filter.judge(&request) == Judgement::Block
    }

    #[test]
    fn well_known_trackers_are_blocked_before_any_download() {
        let filter = Filters::built_in();
        for url in [
            "https://www.google-analytics.com/analytics.js",
            "https://static.criteo.net/js/ld/ld.js",
            "https://connect.facebook.net/en_US/fbevents.js",
        ] {
            assert!(blocks(&filter, url), "{url}");
        }
        assert!(!blocks(&filter, "https://cdn.news.test/app.js"));
        assert!(!blocks(
            &filter,
            "https://connect.facebook.net/en_US/sdk.js"
        ));
    }

    #[test]
    fn missing_lists_are_due_and_recent_ones_are_not() {
        let mut setup = Setup::new();
        setup.filters.refresh(NOW);
        assert!(matches!(&setup.news()[..], [FilterNews::Due(due)] if due.len() == 2));

        setup.download(NOW, [Ok(LIST), Ok(LIST)]);
        assert!(matches!(&setup.news()[..], [FilterNews::Ready(_)]));
        setup.filters.refresh(NOW.plus(LIST_LIFE - 1));
        assert!(setup.news().is_empty());
        setup.filters.refresh(NOW.plus(LIST_LIFE));
        assert!(matches!(&setup.news()[..], [FilterNews::Due(due)] if due.len() == 2));
    }

    #[test]
    fn downloaded_lists_complete_ours_and_are_there_at_the_next_launch() {
        let mut setup = Setup::new();
        setup.download(NOW, [Ok(LIST), Err(FetchError::TimedOut)]);
        let check = |news: &[FilterNews]| {
            let Some(FilterNews::Ready(filter)) = news.first() else {
                panic!("no filter: {news:?}");
            };
            assert!(blocks(filter, "https://public-list.test/a.js"));
            assert!(blocks(filter, "https://www.google-analytics.com/a.js"));
        };
        check(&setup.news());
        let Setup { directory, .. } = setup;
        let mut next = Setup::on(directory);
        next.filters.refresh(NOW);
        check(&next.news());
    }

    #[test]
    fn a_page_in_the_place_of_a_list_is_ignored() {
        let mut setup = Setup::new();
        let portal = b"<!doctype html>Please sign in".as_slice();
        setup.download(NOW, [Ok(portal), Ok(portal)]);
        assert!(setup.news().is_empty());
    }

    #[test]
    fn lists_are_looked_at_once_per_hour() {
        let mut setup = Setup::new();
        setup.filters.check(NOW);
        assert_eq!(setup.news().len(), 1);
        setup.filters.check(NOW.plus(CHECK_EVERY - 1));
        assert!(setup.news().is_empty());
        setup.filters.check(NOW.plus(CHECK_EVERY));
        assert_eq!(setup.news().len(), 1);
    }

    #[test]
    fn a_list_on_its_way_is_not_asked_twice() {
        let mut setup = Setup::new();
        assert!(setup.filters.download(AskId(1), LISTS[0].name).is_some());
        assert!(setup.filters.download(AskId(2), LISTS[0].name).is_none());
    }
}
