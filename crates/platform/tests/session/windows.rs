use crate::private::is_private;
use accesskit::{Node, NodeId, Role, TreeId, TreeInfo, TreeUpdate};
use solstice_application::ports::system::WindowPlacement;
use solstice_domain::geometry::{Rect as Frame, Size};
use solstice_platform::{
    AccessibilityBridge, InputTranslator, PlacementTracker, WindowControls, WindowOptions,
    create_window,
};
use solstice_ui::geometry::Point;
use solstice_ui::input::Cursor;
use solstice_ui::scene::Rect;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::platform::x11::EventLoopBuilderExtX11;
use winit::window::{Window, WindowId};

pub(crate) fn icon() -> Vec<u8> {
    let picture = image::RgbaImage::from_fn(16, 16, |x, y| {
        image::Rgba([x as u8 * 16, y as u8 * 16, 200, 255])
    });
    let mut png = std::io::Cursor::new(Vec::new());
    picture.write_to(&mut png, image::ImageFormat::Png).unwrap();
    png.into_inner()
}

const FRAME: Frame = Frame::new(100.0, 80.0, 640.0, 480.0);

struct App {
    window: Option<Window>,
    bridge: Option<AccessibilityBridge>,
    input: InputTranslator,
    tracker: PlacementTracker,
    remembered: Option<WindowPlacement>,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let icon = icon();
        let options = WindowOptions {
            title: "Solstice",
            placement: Some(WindowPlacement {
                frame: FRAME,
                maximized: false,
                fullscreen: false,
            }),
            size: Size::new(800.0, 600.0),
            min_size: Size::new(480.0, 320.0),
            icon: Some(&icon),
            dark: Some(true),
            invitation: None,
        };
        let window = create_window(event_loop, &options).unwrap();
        self.bridge = Some(AccessibilityBridge::new(event_loop, &window, |_| {}));
        window.set_visible(true);
        for cursor in [Cursor::Text, Cursor::Hidden, Cursor::Default] {
            window.show_cursor(cursor);
        }
        window.set_text_area(Some(Rect::new(10.0, 10.0, 100.0, 20.0)));
        window.set_text_area(None);
        window.place_traffic_lights(Point::new(12.0, 12.0));
        self.window = Some(window);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let (Some(window), Some(bridge)) = (&self.window, &mut self.bridge) else {
            return;
        };
        bridge.process(window, &event);
        bridge.update(tree);
        let _ = self.input.translate(&event);
        self.remembered = self.tracker.observe(window);
        if matches!(event, WindowEvent::RedrawRequested) {
            event_loop.exit();
        }
    }
}

fn tree() -> TreeUpdate {
    let root = NodeId(0);
    TreeUpdate {
        nodes: vec![(root, Node::new(Role::Window))],
        tree: Some(TreeInfo::new(root)),
        tree_id: TreeId::ROOT,
        focus: root,
    }
}

#[test]
#[ignore = "run by another test, in a session of its own"]
fn a_window_appears_where_it_was_and_hears_the_system() {
    if !is_private() {
        return;
    }
    let event_loop = EventLoop::builder().with_any_thread(true).build().unwrap();
    let mut app = App {
        window: None,
        bridge: None,
        input: InputTranslator::new(1.0),
        tracker: PlacementTracker::default(),
        remembered: None,
    };
    event_loop.run_app(&mut app).unwrap();
    let remembered = app.remembered.unwrap();
    assert_eq!(remembered.frame, FRAME);
    assert!(!remembered.fullscreen);
}
