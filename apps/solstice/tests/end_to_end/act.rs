//! One launch of the browser, in a process of its own.

use crate::checks::{self, Act};
use crate::session::Session;
use solstice_testkit::web_server::WebServer;
use std::path::PathBuf;
use std::process::ExitCode;
use std::{env, fs, io};

const PLAY: &str = "--play";

/// What the parent process wants played.
#[derive(Debug)]
pub(crate) struct Asked {
    pub(crate) check: String,
    pub(crate) act: usize,
    pub(crate) directory: PathBuf,
}

impl Asked {
    pub(crate) fn from_command_line() -> Option<Self> {
        let mut arguments = env::args().skip(1);
        if arguments.next()? != PLAY {
            return None;
        }
        Some(Self {
            check: arguments.next()?,
            act: arguments.next()?.parse().ok()?,
            directory: arguments.next()?.into(),
        })
    }

    pub(crate) fn arguments(&self) -> [String; 4] {
        [
            PLAY.into(),
            self.check.clone(),
            self.act.to_string(),
            self.directory.to_string_lossy().into_owned(),
        ]
    }

    pub(crate) fn play(&self) -> ExitCode {
        let log = tracing_subscriber::fmt()
            .with_max_level(tracing::Level::WARN)
            .with_writer(io::stderr);
        log.init();
        let mut checks = checks::all().into_iter();
        let check = checks.find(|check| check.name == self.check);
        let act: Act = check.expect("it exists").acts[self.act];
        // A panic ends the process, which is what the parent looks at.
        act(&self.directory);
        ExitCode::SUCCESS
    }
}

/// Serves the pages of a scenario at the same address in every act: the browser remembers it.
pub(crate) fn serve(
    directory: &std::path::Path,
    site: solstice_testkit::web_server::Site,
) -> WebServer {
    let note = directory.join("port");
    let known = fs::read_to_string(&note).ok();
    let port = known.and_then(|port| port.parse().ok()).unwrap_or(0);
    let server = WebServer::start_at(port, site).expect("a free port");
    fs::write(note, server.address().port().to_string()).expect("a writable directory");
    server
}

/// Launches the browser on the pages of `site`.
pub(crate) fn launch(
    directory: &std::path::Path,
    site: solstice_testkit::web_server::Site,
) -> Session {
    let server = serve(directory, site);
    Session::start(directory, server)
}
