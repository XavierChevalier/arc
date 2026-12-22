//! Bridge between the accessibility tree of the interface and the assistive technologies of the
//! system.

use accesskit::{ActionHandler, ActionRequest, ActivationHandler, DeactivationHandler, TreeUpdate};
use accesskit_winit::Adapter;
use std::sync::Arc;
use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;
use winit::window::Window;

/// What an assistive technology wants from a window.
#[derive(Clone, Debug, PartialEq)]
pub enum AccessibilityRequest {
    /// Somebody is listening: send a full tree with [`AccessibilityBridge::update`], then
    /// changes as they happen.
    Tree,
    Action(ActionRequest),
    /// Nobody listens any more.
    Stop,
}

/// One per window. Costs nothing until an assistive technology shows up.
pub struct AccessibilityBridge {
    adapter: Adapter,
}

impl std::fmt::Debug for AccessibilityBridge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AccessibilityBridge")
            .finish_non_exhaustive()
    }
}

impl AccessibilityBridge {
    /// `deliver` is called from any thread. The window must not have been shown yet.
    pub fn new(
        event_loop: &ActiveEventLoop,
        window: &Window,
        deliver: impl Fn(AccessibilityRequest) + Send + Sync + 'static,
    ) -> Self {
        let deliver = Deliver(Arc::new(deliver));
        let adapter = Adapter::with_direct_handlers(
            event_loop,
            window,
            deliver.clone(),
            deliver.clone(),
            deliver,
        );
        Self { adapter }
    }

    /// Call it with each event of the window, before anything else.
    pub fn process(&mut self, window: &Window, event: &WindowEvent) {
        self.adapter.process_event(window, event);
    }

    /// `build` runs only if somebody is listening.
    pub fn update(&mut self, build: impl FnOnce() -> TreeUpdate) {
        self.adapter.update_if_active(build);
    }
}

#[derive(Clone)]
struct Deliver(Arc<dyn Fn(AccessibilityRequest) + Send + Sync>);

impl ActivationHandler for Deliver {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        (self.0)(AccessibilityRequest::Tree);
        // Called from another thread than the one that owns the interface: the tree follows.
        None
    }
}

impl ActionHandler for Deliver {
    fn do_action(&mut self, request: ActionRequest) {
        (self.0)(AccessibilityRequest::Action(request));
    }
}

impl DeactivationHandler for Deliver {
    fn deactivate_accessibility(&mut self) {
        (self.0)(AccessibilityRequest::Stop);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use accesskit::{Action, NodeId, TreeId};
    use std::sync::Mutex;

    #[test]
    fn requests_reach_the_application_in_order() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let requests = Arc::clone(&log);
        let mut deliver = Deliver(Arc::new(move |request| {
            requests.lock().unwrap().push(request);
        }));
        let press = ActionRequest {
            action: Action::Click,
            target_tree: TreeId::ROOT,
            target_node: NodeId(3),
            data: None,
        };
        assert!(deliver.request_initial_tree().is_none());
        deliver.do_action(press.clone());
        deliver.deactivate_accessibility();
        assert_eq!(
            *log.lock().unwrap(),
            [
                AccessibilityRequest::Tree,
                AccessibilityRequest::Action(press),
                AccessibilityRequest::Stop
            ]
        );
    }
}
