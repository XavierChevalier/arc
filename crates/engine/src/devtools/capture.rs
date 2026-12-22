use super::mosaic::stitch;
use super::protocol::Command;
use super::worlds::Session;
use crate::locks::lock;
use crate::page::Page;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::Deserialize;
use serde_json::{Value, json};
use solstice_application::ports::engine::{CaptureArea, EngineEvent};
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Instant;

/// Longest side of a picture in physical pixels: graphics drivers go no further.
const LONGEST: f64 = 16_384.0;

/// Geometry of a page in its own pixels.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Layout {
    css_visual_viewport: Viewport,
    css_content_size: Content,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Viewport {
    page_x: f64,
    page_y: f64,
    client_width: f64,
    client_height: f64,
}

#[derive(Clone, Copy, Debug, Deserialize)]
struct Content {
    width: f64,
    height: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Clip {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl Page {
    /// Takes a picture; reports an empty one if that is impossible.
    pub(crate) fn capture(self: &Arc<Self>, area: CaptureArea, scale: f64) {
        self.note_bars();
        let measure = Command::new("Page.getLayoutMetrics", json!({}));
        self.ask(&Session::Page, &measure, move |page, layout| {
            let clips = layout
                .ok()
                .and_then(|layout| serde_json::from_value::<Layout>(layout).ok())
                .and_then(|layout| clip(area, layout, scale).map(|clip| tiles(clip, layout, scale)))
                .unwrap_or_default();
            if !clips.is_empty() {
                lock(&page.view).posing = Some(Instant::now());
            }
            if clips.is_empty() {
                page.deliver(Vec::new());
            } else {
                page.shoot(clips, Vec::new());
            }
        });
    }

    /// Off screen, Chromium only paints what fits in the page. A long capture is made of several.
    fn shoot(self: &Arc<Self>, mut clips: VecDeque<Clip>, mut done: Vec<Vec<u8>>) {
        let Some(clip) = clips.pop_front() else {
            self.stop_posing(|page| page.assemble(done));
            return;
        };
        let command = Command::new(
            "Page.captureScreenshot",
            json!({
                "format": "png",
                "captureBeyondViewport": true,
                "clip": {
                    "x": clip.x, "y": clip.y, "width": clip.width, "height": clip.height, "scale": 1,
                },
            }),
        );
        self.ask(&Session::Page, &command, move |page, picture| match picture
            .ok()
            .and_then(|picture| decode(&picture))
        {
            Some(picture) => {
                done.push(picture);
                page.keep_posing();
                page.once_put_back(|page| page.shoot(clips, done));
            }
            None => {
                page.stop_posing(|page| page.deliver(Vec::new()));
            }
        });
    }

    /// Chromium answers with a picture, then allows the scroll bars it had hidden. The next
    /// picture, if asked for at once, would find them hidden and leave them so. The page itself
    /// answers this question: that takes long enough for everything to be in its place.
    fn once_put_back(self: &Arc<Self>, then: impl FnOnce(&Arc<Self>) + Send + 'static) {
        let question = Command::new("Page.getLayoutMetrics", json!({}));
        self.ask(&Session::Page, &question, |page, _| then(page));
    }

    fn keep_posing(&self) {
        let mut view = lock(&self.view);
        view.posing = view.posing.map(|_| Instant::now());
    }

    /// Shows the page again, as it is now, before going on.
    fn stop_posing(self: &Arc<Self>, then: impl FnOnce(&Arc<Self>) + Send + 'static) {
        // Chromium answers before the page is back in its place. What it paints for this picture,
        // which nobody looks at, is.
        let smallest = json!({ "format": "jpeg", "quality": 1 });
        let command = Command::new("Page.captureScreenshot", smallest);
        self.ask(&Session::Page, &command, |page, _| {
            page.once_put_back(|page| {
                page.show_bars();
                {
                    let mut view = lock(&page.view);
                    view.posing = None;
                    view.repaint = true;
                }
                page.shared.outbox.request_collection();
                then(page);
            });
        });
    }

    fn assemble(self: &Arc<Self>, mut tiles: Vec<Vec<u8>>) {
        if tiles.len() < 2 {
            self.deliver(tiles.pop().unwrap_or_default());
            return;
        }
        // Compressing a long picture takes a moment, during which pages must stay responsive.
        let page = Arc::clone(self);
        std::thread::spawn(move || {
            let picture = stitch(&tiles).unwrap_or_else(|error| {
                tracing::warn!(%error, "a capture could not be assembled");
                Vec::new()
            });
            page.deliver(picture);
        });
    }

    fn deliver(&self, png: Vec<u8>) {
        self.report(|tab| EngineEvent::Captured { tab, png });
    }
}

fn decode(picture: &Value) -> Option<Vec<u8>> {
    STANDARD.decode(picture.get("data")?.as_str()?).ok()
}

/// The part of the page to draw. Regions are given relative to what is on screen.
fn clip(area: CaptureArea, layout: Layout, scale: f64) -> Option<Clip> {
    let view = layout.css_visual_viewport;
    let longest = LONGEST / scale.max(0.1);
    let clip = match area {
        CaptureArea::Viewport => Clip {
            x: view.page_x,
            y: view.page_y,
            width: view.client_width,
            height: view.client_height,
        },
        CaptureArea::FullPage => Clip {
            x: 0.0,
            y: 0.0,
            width: layout.css_content_size.width.min(longest),
            height: layout.css_content_size.height.min(longest),
        },
        CaptureArea::Region {
            x,
            y,
            width,
            height,
        } => {
            let (x, y) = (f64::from(x), f64::from(y));
            Clip {
                x: view.page_x + x,
                y: view.page_y + y,
                width: f64::from(width).min(view.client_width - x),
                height: f64::from(height).min(view.client_height - y),
            }
        }
    };
    (clip.width >= 1.0 && clip.height >= 1.0).then_some(clip)
}

/// Cuts a clip in pieces no higher than the page, along physical pixels.
fn tiles(clip: Clip, layout: Layout, scale: f64) -> VecDeque<Clip> {
    let scale = scale.max(0.1);
    let height = ((layout.css_visual_viewport.client_height * scale).floor() / scale).max(1.0);
    let end = clip.y + clip.height;
    std::iter::successors(Some(clip.y), |y| Some(y + height))
        .take_while(|y| *y < end)
        .map(|y| Clip {
            y,
            height: height.min(end - y),
            ..clip
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAYOUT: Layout = Layout {
        css_visual_viewport: Viewport {
            page_x: 0.0,
            page_y: 300.0,
            client_width: 800.0,
            client_height: 600.0,
        },
        css_content_size: Content {
            width: 800.0,
            height: 50_000.0,
        },
    };

    #[test]
    fn a_region_follows_the_scrolled_page_and_stays_on_screen() {
        let region = CaptureArea::Region {
            x: 700,
            y: 10,
            width: 200,
            height: 50,
        };
        assert_eq!(
            clip(region, LAYOUT, 1.0),
            Some(Clip {
                x: 700.0,
                y: 310.0,
                width: 100.0,
                height: 50.0
            })
        );
    }

    #[test]
    fn a_region_outside_of_the_screen_gives_no_picture() {
        let region = CaptureArea::Region {
            x: 900,
            y: 10,
            width: 200,
            height: 50,
        };
        assert_eq!(clip(region, LAYOUT, 1.0), None);
    }

    #[test]
    fn an_endless_page_is_cut_where_drivers_stop() {
        let clip = clip(CaptureArea::FullPage, LAYOUT, 2.0).unwrap();
        assert!((clip.height - LONGEST / 2.0).abs() < 1e-9);
    }

    #[test]
    fn a_long_capture_is_cut_in_pieces_that_touch() {
        let whole = Clip {
            x: 0.0,
            y: 0.0,
            width: 800.0,
            height: 1300.0,
        };
        let tiles = tiles(whole, LAYOUT, 1.0);
        let places: Vec<(f64, f64)> = tiles.iter().map(|tile| (tile.y, tile.height)).collect();
        assert_eq!(places, [(0.0, 600.0), (600.0, 600.0), (1200.0, 100.0)]);
    }

    #[test]
    fn a_picture_that_is_not_valid_is_not_delivered() {
        assert_eq!(decode(&json!({ "data": "aGk=" })), Some(b"hi".to_vec()));
        assert_eq!(decode(&json!({ "data": "?" })), None);
        assert_eq!(decode(&json!({})), None);
    }
}
