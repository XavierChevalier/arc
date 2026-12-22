use solstice_domain::ids::DownloadId;
use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

/// Everything the engine needs to know before it starts. Nothing is read from the environment.
#[derive(Clone, Debug)]
pub struct EngineOptions {
    /// Absolute directory that receives the profiles. Only one engine may use it at a time.
    pub data_directory: PathBuf,
    /// Language of the texts Chromium writes itself, e.g. `fr`.
    pub locale: String,
    /// Languages announced to sites, by order of preference, e.g. `fr-FR`, `fr`, `en`.
    pub accept_languages: Vec<String>,
    pub sandbox: Sandbox,
    pub display: Display,
    pub graphics: Graphics,
    /// Product part of the user agent. Chromium's own by default, which sites know how to serve.
    pub user_agent_product: Option<String>,
    /// Opens the `DevTools` protocol to every program of this machine. Never set it for a user.
    pub remote_debugging_port: Option<u16>,
    /// Where Chromium's resources are, when they are not next to its library.
    pub resources: Option<PathBuf>,
    /// First identifier given to a download, greater than those already in the user's history.
    pub first_download: DownloadId,
    /// More Chromium switches, without their leading dashes.
    pub extra_switches: Vec<(String, Option<String>)>,
    pub wake: Wake,
}

impl EngineOptions {
    pub fn new(data_directory: impl Into<PathBuf>, wake: Wake) -> Self {
        Self {
            data_directory: data_directory.into(),
            locale: "en-US".to_owned(),
            accept_languages: vec!["en-US".to_owned(), "en".to_owned()],
            sandbox: Sandbox::Enabled,
            display: Display::System,
            graphics: Graphics::Hardware,
            user_agent_product: None,
            remote_debugging_port: None,
            resources: None,
            first_download: DownloadId(1),
            extra_switches: Vec::new(),
            wake,
        }
    }
}

/// Chromium isolates sites from the system with its sandbox.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sandbox {
    #[default]
    Enabled,
    /// Only for containers that run as root, where the sandbox cannot start. A site that breaks
    /// Chromium then has the rights of the user.
    Disabled,
}

/// Pages are always painted off screen, but the clipboard and the scale of the screen come from
/// the display server. On macOS, `System` is the only one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Display {
    /// On Linux, a server of X11. Wayland sessions have one too, for the applications that need it,
    /// and pages do: Wayland gives the clipboard to the window that has the keyboard, and pages have
    /// no window. They could then neither give what they copy nor paste what others did. Chromium
    /// does not start without this server.
    #[default]
    System,
    /// Where there is Wayland and nothing else: pages keep their clipboard for themselves.
    Wayland,
    /// No display server at all.
    None,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Graphics {
    #[default]
    Hardware,
    Software,
}

/// Called from any thread when [`pump`](crate::CefEngine) has work to do after a delay. A later
/// call does not cancel the previous one, which may come from another thread, for something else.
///
/// The engine also has deadlines of its own that it does not announce: the host pumps about every
/// 33 ms while things happen to pages, and once in a while the rest of the time.
#[derive(Clone)]
pub struct Wake(Arc<dyn Fn(Duration) + Send + Sync>);

impl Wake {
    pub fn new(wake: impl Fn(Duration) + Send + Sync + 'static) -> Self {
        Self(Arc::new(wake))
    }

    pub(crate) fn after(&self, delay: Duration) {
        (self.0)(delay);
    }

    pub(crate) fn now(&self) {
        self.after(Duration::ZERO);
    }
}

impl fmt::Debug for Wake {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Wake")
    }
}
