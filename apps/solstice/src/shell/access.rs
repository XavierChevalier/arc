//! What assistive technologies are told: the interface, with what pages say in their place. And
//! what they ask for.

use super::Shell;
use super::view::WindowView;
use crate::host::{Engine, Host};
use solstice_domain::ids::{TabId, WindowId};
use solstice_engine::Telling;
use solstice_platform::AccessibilityRequest;
use solstice_ui::accesskit::{Action, ActionRequest, Affine, Node, NodeId, Rect, TreeUpdate, Vec2};
use solstice_views::SURFACE_KEY;
use std::collections::BTreeMap;

/// What the assistive technologies that listen to a window know of it.
#[derive(Debug, Default)]
pub(super) struct Audience {
    pub(super) listens: bool,
    /// Something was drawn since they were last told.
    pub(super) is_behind: bool,
    focus: Option<NodeId>,
    pages: BTreeMap<TabId, Told>,
}

/// A page they know.
#[derive(Clone, Copy, Debug)]
struct Told {
    root: NodeId,
    focus: NodeId,
}

impl Shell {
    pub(super) fn assist(
        &mut self,
        host: &mut dyn Host,
        id: WindowId,
        request: &AccessibilityRequest,
    ) {
        let Some(view) = self.windows.get_mut(&id) else {
            return;
        };
        match request {
            AccessibilityRequest::Tree => {
                view.audience = Audience {
                    listens: true,
                    is_behind: true,
                    ..Audience::default()
                };
                self.engine.describe_pages(true);
            }
            AccessibilityRequest::Action(action) => self.act_on(host, id, action),
            AccessibilityRequest::Stop => {
                view.audience = Audience::default();
                let someone = self.windows.values().any(|view| view.audience.listens);
                self.engine.describe_pages(someone);
            }
        }
    }

    fn act_on(&mut self, host: &mut dyn Host, id: WindowId, request: &ActionRequest) {
        let Some(view) = self.windows.get_mut(&id) else {
            return;
        };
        let pages: Vec<TabId> = view.audience.pages.keys().copied().collect();
        let Some(tab) = pages
            .into_iter()
            .find(|tab| self.engine.is_in_page(*tab, request.target_node))
        else {
            let response = view.ui.accessibility_action(request);
            self.follow(host, id, response);
            return;
        };
        if matches!(
            request.action,
            Action::Focus | Action::Click | Action::SetValue
        ) {
            // Inside the page, only what it holds would have the keyboard.
            let response = view.ui.focus((SURFACE_KEY, tab.0));
            self.follow(host, id, response);
        }
        self.engine.act_on_page(tab, request);
    }

    /// Tells those who listen to a window what changed in it.
    pub(super) fn publish(&mut self, host: &mut dyn Host) {
        for (id, view) in &mut self.windows {
            if !view.audience.listens {
                continue;
            }
            let focus = view.ui.focus_node();
            let is_behind = view.audience.is_behind || view.audience.focus != Some(focus);
            let has_news = || {
                let mut pages = view.surfaces.iter().filter(|place| place.visible);
                pages.any(|place| self.engine.has_news(TabId(place.surface)))
            };
            if is_behind || has_news() {
                view.audience.is_behind = false;
                view.audience.focus = Some(focus);
                let engine = &mut *self.engine;
                host.publish(*id, &mut || describe(view, engine));
            }
        }
    }
}

/// The interface is described whole, and pages by what changed in them: they may be long.
fn describe(view: &mut WindowView, engine: &mut dyn Engine) -> TreeUpdate {
    let mut description = view.describe();
    let known = std::mem::take(&mut view.audience.pages);
    for place in view.surfaces.iter().filter(|place| place.visible) {
        let tab = TabId(place.surface);
        let frame = view.ui.surface_node(place.surface);
        let mut nodes = description.nodes.iter_mut();
        let Some((frame, node)) = nodes.find(|(id, _)| Some(*id) == frame) else {
            continue;
        };
        let before = known.get(&tab).copied();
        let news = engine.page_description(
            tab,
            match before {
                Some(_) => Telling::Changes,
                None => Telling::Everything,
            },
        );
        let told = news.as_ref().map(|page| Told {
            root: page.root,
            focus: page.focus,
        });
        let Some(told) = told.or(before) else {
            continue;
        };
        hold(node, told.root);
        if description.focus == *frame {
            description.focus = told.focus;
        }
        view.audience.pages.insert(tab, told);
        description
            .nodes
            .extend(news.into_iter().flat_map(|page| page.nodes));
    }
    description
}

/// Puts a page in its frame: pages are described from their own corner.
fn hold(frame: &mut Node, page: NodeId) {
    if let Some(place) = frame.bounds() {
        frame.set_transform(Affine::translate(Vec2::new(place.x0, place.y0)));
        frame.set_bounds(Rect::new(0.0, 0.0, place.width(), place.height()));
    }
    frame.set_children(vec![page]);
}
