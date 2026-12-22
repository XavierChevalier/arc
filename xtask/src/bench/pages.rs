//! The pages both browsers open, and what these say of what happened to them.

use solstice_testkit::web_server::{Request, Response, Site, WebServer};
use std::io;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

/// Longer than anything a browser in good health takes.
const PATIENCE: Duration = Duration::from_secs(40);

/// Says when something of the page is on screen.
const ARRIVAL: &str = "<!doctype html><title>Arrival</title>
<style>body { margin: 40px; font: 18px sans-serif } h1 { color: teal }</style>
<h1>Arrival</h1><p>A page as simple as they come.
<script>new PerformanceObserver(() => fetch('/painted')).observe({ type: 'paint', buffered: true })</script>";

/// Scrolls by itself, and says how regularly it was drawn.
const JOURNEY: &str = "<!doctype html><title>Journey</title>
<style>
  body { margin: 0; font: 16px sans-serif; background: #eef }
  main { display: grid; grid-template-columns: repeat(4, 1fr); gap: 20px; padding: 20px }
  div { height: 180px; border-radius: 16px; padding: 16px; box-shadow: 0 6px 24px #0003;
        background: linear-gradient(135deg, hsl(var(--hue) 80% 80%), white) }
</style><main></main><script>
  document.querySelector('main').innerHTML = Array.from({ length: 1200 }, (_, index) =>
    `<div style='--hue: ${index * 7 % 360}'><b>Card ${index}</b><p>Some words to read</div>`).join('');
  const times = [];
  const step = (now) => {
    times.push(now);
    scrollBy(0, 14);
    if (now - times[0] < 4000) return requestAnimationFrame(step);
    const gaps = times.slice(1).map((time, index) => time - times[index]);
    const lasted = (times.at(-1) - times[0]) / 1000;
    const late = gaps.filter((gap) => gap > 25).length;
    fetch(`/scrolled?${gaps.length / lasted},${100 * late / gaps.length}`);
  };
  onload = () => setTimeout(() => requestAnimationFrame(step), 1000);
</script>";

/// Many of these are open at once.
const ARTICLE: &str = "<!doctype html><title>Article</title>
<style>body { max-width: 700px; margin: auto; font: 18px serif }</style><canvas></canvas><script>
  const canvas = document.querySelector('canvas');
  [canvas.width, canvas.height] = [700, 400];
  const brush = canvas.getContext('2d');
  for (let x = 0; x < 700; x += 7) {
    brush.fillStyle = `hsl(${x} 70% 60%)`;
    brush.fillRect(x, 0, 7, 400);
  }
  for (let index = 0; index < 400; index++)
    document.body.append(Object.assign(document.createElement('p'),
      { textContent: `Paragraph ${index}. `.repeat(12) }));
  onload = () => setTimeout(() => fetch(`/settled?${Number(!document.hidden)}`), 2000);
</script>";

/// What a page said, and when.
#[derive(Debug)]
pub(super) struct Word {
    pub(super) at: Instant,
    path: String,
    figures: Vec<f64>,
}

#[derive(Debug)]
pub(super) struct Pages {
    server: WebServer,
    words: Receiver<Word>,
}

impl Pages {
    pub(super) fn serve() -> io::Result<Self> {
        let (sender, words) = mpsc::channel();
        let mut site = Site::new()
            .page("/arrival", ARRIVAL)
            .page("/journey", JOURNEY)
            .page("/article", ARTICLE);
        for path in ["/painted", "/scrolled", "/settled"] {
            let sender = sender.clone();
            site = site.route(path, move |request| {
                // Nobody listens any more once the measures are over.
                let _ = sender.send(heard(request));
                Response::text("")
            });
        }
        let server = WebServer::start(site)?;
        Ok(Self { server, words })
    }

    pub(super) fn url(&self, path: &str) -> String {
        self.server.url(path)
    }

    /// Several articles, each with an address of its own.
    pub(super) fn articles(&self, count: usize) -> Vec<String> {
        let address = |index| self.url(&format!("/article?{index}"));
        (0..count).map(address).collect()
    }

    /// Forgets what the pages of the last browser said.
    pub(super) fn listen_anew(&self) {
        while self.words.try_recv().is_ok() {}
    }

    /// Waits for a page to say something at `path`. `None` if none does.
    pub(super) fn wait_for(&self, path: &str) -> Option<Word> {
        let end = Instant::now() + PATIENCE;
        loop {
            let left = end.saturating_duration_since(Instant::now());
            match self.words.recv_timeout(left) {
                Ok(word) if word.path == path => return Some(word),
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => return None,
            }
        }
    }
}

impl Word {
    #[cfg(test)]
    pub(super) fn said(path: &str, figure: f64) -> Self {
        Self {
            at: Instant::now(),
            path: path.into(),
            figures: vec![figure],
        }
    }

    pub(super) fn figures(&self) -> &[f64] {
        &self.figures
    }
}

fn heard(request: &Request) -> Word {
    let figures = request.query.split(',').map(str::parse);
    Word {
        at: Instant::now(),
        path: request.path.clone(),
        figures: figures.filter_map(Result::ok).collect(),
    }
}
