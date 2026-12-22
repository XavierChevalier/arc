use super::*;
use crate::linux::pipes::is_readable;
use crate::reporter::testing::{next, wait_until};
use std::fs::File;
use std::io::Write as _;
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicBool, Ordering};
use wayland_client::protocol::wl_compositor::WlCompositor;
use wayland_protocols::xdg::activation::v1::server::xdg_activation_v1 as activation;
use wayland_server::backend::{ClientData, ClientId, DisconnectReason};
use wayland_server::protocol::wl_data_device_manager::DndAction;
use wayland_server::protocol::{
    wl_compositor, wl_data_device, wl_data_device_manager, wl_data_offer, wl_seat, wl_surface,
};
use wayland_server::{
    Client, DataInit, Dispatch, Display, DisplayHandle, GlobalDispatch, New, Resource,
};

/// A desktop where the user drags a file over the first window as soon as there is one, and drops
/// it there. It says what applications ask of it.
struct Desktop {
    form: &'static str,
    list: &'static [u8],
    log: Sender<String>,
    device: Option<wl_data_device::WlDataDevice>,
}

/// Notes that the application has left.
struct Presence(Arc<AtomicBool>);

impl ClientData for Presence {
    fn initialized(&self, _: ClientId) {}

    fn disconnected(&self, _: ClientId, _: DisconnectReason) {
        self.0.store(true, Ordering::SeqCst);
    }
}

impl Desktop {
    fn say(&self, line: impl Into<String>) {
        // The test may have seen enough.
        let _ = self.log.send(line.into());
    }

    fn device(&self) -> &wl_data_device::WlDataDevice {
        self.device.as_ref().unwrap()
    }

    fn drag_over(&self, surface: &wl_surface::WlSurface, handle: &DisplayHandle) {
        let device = self.device();
        let client = handle.get_client(device.id()).unwrap();
        let offer = client
            .create_resource::<wl_data_offer::WlDataOffer, (), Self>(handle, device.version(), ())
            .unwrap();
        device.data_offer(&offer);
        offer.offer(self.form.into());
        device.enter(1, surface, 10.0, 20.0, Some(&offer));
        device.motion(2, 30.5, 40.0);
    }

    fn answer_drop(&self, offer: &wl_data_offer::WlDataOffer, request: wl_data_offer::Request) {
        use wl_data_offer::Request;
        match request {
            Request::Accept { mime_type, .. } => {
                self.say(format!("accept {mime_type:?}"));
                if mime_type.is_none() {
                    // As a button released over somebody who does not want it.
                    self.device().leave();
                }
            }
            Request::SetActions { dnd_actions, .. }
                if dnd_actions.into_result().unwrap() == DndAction::Copy =>
            {
                offer.action(DndAction::Copy);
                self.device().drop();
            }
            Request::Receive { mime_type, fd } => {
                self.say(format!("receive {mime_type}"));
                File::from(fd).write_all(self.list).unwrap();
            }
            Request::Finish => self.say("finish"),
            Request::Destroy => self.say("destroy"),
            _ => {}
        }
    }
}

/// What the desktop has, and what it does when it is asked for something.
macro_rules! desktop {
    ($($interface:ty => $answer:expr),* $(,)?) => {$(
        impl GlobalDispatch<$interface, ()> for Desktop {
            fn bind(
                _: &mut Self,
                _: &DisplayHandle,
                _: &Client,
                resource: New<$interface>,
                (): &(),
                init: &mut DataInit<'_, Self>,
            ) {
                init.init(resource, ());
            }
        }

        impl Dispatch<$interface, ()> for Desktop {
            fn request(
                desktop: &mut Self,
                _: &Client,
                resource: &$interface,
                request: <$interface as Resource>::Request,
                (): &(),
                handle: &DisplayHandle,
                init: &mut DataInit<'_, Self>,
            ) {
                type Request = <$interface as Resource>::Request;
                type Init<'a, 'b> = &'a mut DataInit<'b, Desktop>;
                let answer: fn(&mut Self, &$interface, Request, &DisplayHandle, Init<'_, '_>) =
                    $answer;
                answer(desktop, resource, request, handle, init);
            }
        }
    )*};
}

desktop! {
    wl_seat::WlSeat => |_, _, _, _, _| {},
    wl_surface::WlSurface => |_, _, _, _, _| {},
    wl_data_device::WlDataDevice => |_, _, _, _, _| {},
    wl_data_offer::WlDataOffer => |desktop, offer, request, _, _| {
        desktop.answer_drop(offer, request);
    },
    wl_compositor::WlCompositor => |desktop, _, request, handle, init| {
        if let wl_compositor::Request::CreateSurface { id } = request {
            let surface = init.init(id, ());
            desktop.drag_over(&surface, handle);
        }
    },
    wl_data_device_manager::WlDataDeviceManager => |desktop, _, request, _, init| {
        if let wl_data_device_manager::Request::GetDataDevice { id, .. } = request {
            desktop.device = Some(init.init(id, ()));
        }
    },
    activation::XdgActivationV1 => |desktop, _, request, _, _| {
        if let activation::Request::Activate { token, .. } = request {
            desktop.say(format!("activate {token}"));
        }
    },
}

/// Starts the desktop, which lasts as long as the application is connected.
fn desktop(form: &'static str, list: &'static [u8]) -> (Connection, Receiver<String>) {
    let (theirs, ours) = UnixStream::pair().unwrap();
    let (log, lines) = channel();
    thread::spawn(move || {
        let mut display = Display::<Desktop>::new().unwrap();
        let mut handle = display.handle();
        handle.create_global::<Desktop, wl_compositor::WlCompositor, ()>(4, ());
        handle.create_global::<Desktop, wl_seat::WlSeat, ()>(5, ());
        handle.create_global::<Desktop, wl_data_device_manager::WlDataDeviceManager, ()>(3, ());
        handle.create_global::<Desktop, activation::XdgActivationV1, ()>(1, ());
        let has_left = Arc::new(AtomicBool::new(false));
        let presence = Presence(Arc::clone(&has_left));
        handle.insert_client(theirs, Arc::new(presence)).unwrap();
        let mut desktop = Desktop {
            form,
            list,
            log,
            device: None,
        };
        while !has_left.load(Ordering::SeqCst) {
            is_readable(display.as_fd(), PATIENCE).unwrap();
            display.dispatch_clients(&mut desktop).unwrap();
            display.flush_clients().unwrap();
        }
    });
    (Connection::from_socket(ours).unwrap(), lines)
}

/// The rest of the application, which has a window.
struct Application;

impl wayland_client::Dispatch<WlRegistry, GlobalListContents> for Application {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(Application: WlCompositor);
delegate_noop!(Application: ignore WlSurface);

/// Opens a window. The queue has to stay as long as the window.
fn open_window(connection: &Connection) -> (WlSurface, EventQueue<Application>) {
    let (globals, queue) = registry_queue_init::<Application>(connection).unwrap();
    let handle = queue.handle();
    let compositor: WlCompositor = globals.bind(&handle, 1..=4, ()).unwrap();
    (compositor.create_surface(&handle, ()), queue)
}

fn said(log: &Receiver<String>, last: &str) -> Vec<String> {
    let mut lines = vec![next(log)];
    while lines.last().is_some_and(|line| line != last) {
        lines.push(next(log));
    }
    lines
}

/// Reads what the desktop says, as winit does.
fn turn(connection: &Connection, guest: &mut WaylandGuest) -> Vec<DroppedFiles> {
    connection.roundtrip().unwrap();
    guest.dropped()
}

#[test]
fn files_dropped_on_a_window_arrive_with_their_place() {
    let (connection, log) = desktop(FILES, b"file:///tmp/a%20b.png\r\nfile:///tmp/c\r\n");
    let (woken, wakes) = channel();
    let wake = Arc::new(move || woken.send(()).unwrap());
    let mut guest = WaylandGuest::on(connection.clone(), wake).unwrap();
    let (window, _queue) = open_window(&connection);
    assert!(turn(&connection, &mut guest).is_empty());
    connection.flush().unwrap();
    let dropped = wait_until(|| turn(&connection, &mut guest).pop());
    next(&wakes);
    let expected = DroppedFiles {
        surface: window.id(),
        place: Point::new(30.5, 40.0),
        paths: ["/tmp/a b.png", "/tmp/c"].map(PathBuf::from).into(),
    };
    assert_eq!(dropped, expected);
    assert_eq!(
        said(&log, "destroy"),
        [
            "accept Some(\"text/uri-list\")",
            "receive text/uri-list",
            "finish",
            "destroy"
        ]
    );
}

#[test]
fn what_is_not_a_file_is_refused_while_it_is_over_the_window() {
    let (connection, log) = desktop("text/plain", b"");
    let mut guest = WaylandGuest::on(connection.clone(), Arc::new(|| {})).unwrap();
    let _window = open_window(&connection);
    turn(&connection, &mut guest);
    assert!(turn(&connection, &mut guest).is_empty());
    assert_eq!(said(&log, "destroy"), ["accept None", "destroy"]);
}

#[test]
fn a_window_comes_to_the_front_with_the_token_it_was_given() {
    let (connection, log) = desktop("text/plain", b"");
    let guest = WaylandGuest::on(connection.clone(), Arc::new(|| {})).unwrap();
    let (window, _queue) = open_window(&connection);
    guest.activate(window.id(), "click-1".into());
    assert_eq!(said(&log, "activate click-1").len(), 1);
}
