//! What winit leaves out of Wayland, on its own connection: files dropped on a window, and windows
//! that come to the front when they are asked to.
//!
//! winit reads what the desktop says and puts what is for us aside, in a queue of our own. Nothing
//! else wakes up for it, so the queue has to be looked at each time the loop turns.

mod files;
#[cfg(test)]
mod tests;

use crate::linux::pipes::read_all;
use solstice_ui::geometry::Point;
use std::fmt;
use std::io;
use std::os::fd::AsFd as _;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::Duration;
use wayland_client::backend::{Backend, ObjectId};
use wayland_client::globals::{GlobalError, GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_data_device::{self, EVT_DATA_OFFER_OPCODE, WlDataDevice};
use wayland_client::protocol::wl_data_device_manager::{DndAction, WlDataDeviceManager};
use wayland_client::protocol::wl_data_offer::{self, WlDataOffer};
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{
    Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum, delegate_noop, event_created_child,
};
use wayland_protocols::xdg::activation::v1::client::xdg_activation_v1::XdgActivationV1;
use winit::event_loop::OwnedDisplayHandle;
use winit::raw_window_handle::{
    HasDisplayHandle as _, HasWindowHandle as _, RawDisplayHandle, RawWindowHandle,
};
use winit::window::Window;

/// Files, one address per line.
const FILES: &str = "text/uri-list";
/// For each piece: an application that hangs must not keep the drop open for ever.
const PATIENCE: Duration = Duration::from_secs(5);
/// Of a list of files.
const MOST: usize = 1024 * 1024;

/// Files of another application that landed on a window, and where.
#[derive(Clone, Debug, PartialEq)]
pub struct DroppedFiles {
    surface: ObjectId,
    pub place: Point,
    pub paths: Vec<PathBuf>,
}

impl DroppedFiles {
    pub fn are_on(&self, window: &Window) -> bool {
        surface_of(window).as_ref() == Some(&self.surface)
    }
}

/// Our place on the connection of winit.
pub struct WaylandGuest {
    guest: Guest,
    queue: EventQueue<Guest>,
    landings: Receiver<Landing>,
    /// The last to go: everything above speaks through it.
    _display: Option<OwnedDisplayHandle>,
}

impl fmt::Debug for WaylandGuest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WaylandGuest").finish_non_exhaustive()
    }
}

impl WaylandGuest {
    /// `None` on X11, where winit does all of it. `wake` is called from any thread, when it is time
    /// to look at [`Self::dropped`].
    pub fn new(
        display: OwnedDisplayHandle,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Option<Self> {
        let RawDisplayHandle::Wayland(handle) = display.display_handle().ok()?.as_raw() else {
            return None;
        };
        #[expect(unsafe_code, reason = "winit gives its connection as a pointer only")]
        // SAFETY: winit gives a valid pointer to its display. `OwnedDisplayHandle` keeps that
        // display open, and is dropped after the last clone of the backend, all of which are in the
        // fields before it: the threads that read files have none.
        let backend = unsafe { Backend::from_foreign_display(handle.display.as_ptr().cast()) };
        let connection = Connection::from_backend(backend);
        Self::on(connection, Arc::new(wake))
            .inspect_err(|error| tracing::warn!(%error, "files cannot be dropped on windows"))
            .ok()
            .map(|guest| Self {
                _display: Some(display),
                ..guest
            })
    }

    fn on(connection: Connection, wake: Wake) -> Result<Self, GlobalError> {
        let (globals, queue) = registry_queue_init::<Guest>(&connection)?;
        let handle = queue.handle();
        let seat = globals.bind::<WlSeat, _, _>(&handle, 1..=5, ());
        let manager = globals.bind::<WlDataDeviceManager, _, _>(&handle, 1..=3, ());
        if let (Ok(seat), Ok(manager)) = (seat, manager) {
            manager.get_data_device(&seat, &handle, ());
        }
        let (landed, landings) = channel();
        let guest = Guest {
            activation: globals.bind(&handle, 1..=1, ()).ok(),
            drag: None,
            offered: Vec::new(),
            copied: None,
            landed,
            wake,
            connection,
        };
        guest.flush();
        Ok(Self {
            guest,
            queue,
            landings,
            _display: None,
        })
    }

    /// Brings a window to the front. The desktop decides, from who gave the token and when.
    pub fn bring_forward(&self, window: &Window, token: String) {
        if let Some(surface) = surface_of(window) {
            self.activate(surface, token);
        }
    }

    fn activate(&self, surface: ObjectId, token: String) {
        let Some(activation) = &self.guest.activation else {
            return;
        };
        if let Ok(surface) = WlSurface::from_id(&self.guest.connection, surface) {
            activation.activate(token, &surface);
            self.guest.flush();
        }
    }

    /// The files that landed since the last call. To call each time the loop turns: what other
    /// applications bring over our windows is also answered here.
    pub fn dropped(&mut self) -> Vec<DroppedFiles> {
        if let Err(error) = self.queue.dispatch_pending(&mut self.guest) {
            // winit is about to say the same, and to stop.
            tracing::debug!(%error, "the display is gone");
        }
        let landed = self.landings.try_iter().map(|(offer, is_agreed, files)| {
            if is_agreed && files.is_some() {
                // The other application may now forget them.
                offer.finish();
            }
            offer.destroy();
            files
        });
        let landed: Vec<_> = landed.flatten().collect();
        self.guest.flush();
        landed
    }
}

fn surface_of(window: &Window) -> Option<ObjectId> {
    let RawWindowHandle::Wayland(handle) = window.window_handle().ok()?.as_raw() else {
        return None;
    };
    #[expect(unsafe_code, reason = "winit gives its surfaces as pointers only")]
    // SAFETY: the pointer is the one of the `wl_surface` of the window, which is borrowed for the
    // call. The identifier remembers by itself whether the surface was destroyed since.
    let id = unsafe { ObjectId::from_ptr(WlSurface::interface(), handle.surface.as_ptr().cast()) };
    id.ok()
}

type Wake = Arc<dyn Fn() + Send + Sync>;
/// What was dropped, whether both sides agreed on copying it, and the files if they were read.
type Landing = (WlDataOffer, bool, Option<DroppedFiles>);

/// Something of another application over one of our windows.
#[derive(Debug)]
struct Drag {
    offer: WlDataOffer,
    surface: ObjectId,
    place: Point,
    brings_files: bool,
    is_agreed: bool,
}

struct Guest {
    connection: Connection,
    activation: Option<XdgActivationV1>,
    drag: Option<Drag>,
    /// The forms of what was announced last.
    offered: Vec<String>,
    /// The clipboard, which is announced here too and which nobody asks for here.
    copied: Option<WlDataOffer>,
    landed: Sender<Landing>,
    wake: Wake,
}

impl Guest {
    fn flush(&self) {
        if let Err(error) = self.connection.flush() {
            tracing::debug!(%error, "the display is gone");
        }
    }

    fn came_over(&mut self, serial: u32, surface: ObjectId, place: Point, offer: WlDataOffer) {
        let brings_files = self.offered.iter().any(|form| form == FILES);
        offer.accept(serial, brings_files.then(|| FILES.to_owned()));
        if offer.version() >= 3 {
            let action = if brings_files {
                DndAction::Copy
            } else {
                DndAction::None
            };
            offer.set_actions(action, action);
        }
        self.drag = Some(Drag {
            offer,
            surface,
            place,
            brings_files,
            is_agreed: false,
        });
        self.flush();
    }

    fn landed(&mut self) {
        let Some(drag) = self.drag.take() else {
            return;
        };
        let pipe = io::pipe().ok().filter(|_| drag.brings_files);
        let Some((reader, writer)) = pipe else {
            drag.offer.destroy();
            return;
        };
        drag.offer.receive(FILES.into(), writer.as_fd());
        // It has its own copy of this end, and closes it when it has said everything.
        self.flush();
        drop(writer);
        let (landed, wake) = (self.landed.clone(), Arc::clone(&self.wake));
        let started = thread::Builder::new()
            .name("dropped-files".into())
            .spawn(move || {
                let paths = read_all(reader, PATIENCE, MOST)
                    .inspect_err(|error| tracing::warn!(%error, "dropped files are lost"))
                    .map(|list| files::files(&list));
                let files = paths.ok().map(|paths| DroppedFiles {
                    surface: drag.surface,
                    place: drag.place,
                    paths,
                });
                if landed.send((drag.offer, drag.is_agreed, files)).is_ok() {
                    wake();
                }
            });
        if let Err(error) = started {
            tracing::error!(%error, "cannot start a thread");
        }
    }
}

impl Dispatch<WlDataDevice, ()> for Guest {
    fn event(
        guest: &mut Self,
        _: &WlDataDevice,
        event: wl_data_device::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_data_device::Event::DataOffer { .. } => guest.offered.clear(),
            wl_data_device::Event::Enter {
                serial,
                surface,
                x,
                y,
                id: Some(offer),
            } => guest.came_over(serial, surface.id(), Point::new(x as f32, y as f32), offer),
            wl_data_device::Event::Motion { x, y, .. } => {
                if let Some(drag) = &mut guest.drag {
                    drag.place = Point::new(x as f32, y as f32);
                }
            }
            wl_data_device::Event::Leave => {
                if let Some(drag) = guest.drag.take() {
                    drag.offer.destroy();
                }
            }
            wl_data_device::Event::Drop => guest.landed(),
            wl_data_device::Event::Selection { id } => {
                if let Some(old) = std::mem::replace(&mut guest.copied, id) {
                    old.destroy();
                }
            }
            _ => {}
        }
    }

    event_created_child!(Guest, WlDataDevice, [
        EVT_DATA_OFFER_OPCODE => (WlDataOffer, ()),
    ]);
}

impl Dispatch<WlDataOffer, ()> for Guest {
    fn event(
        guest: &mut Self,
        offer: &WlDataOffer,
        event: wl_data_offer::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_data_offer::Event::Offer { mime_type } => guest.offered.push(mime_type),
            wl_data_offer::Event::Action { dnd_action } => {
                if let Some(drag) = guest.drag.as_mut().filter(|drag| drag.offer == *offer) {
                    drag.is_agreed = dnd_action == WEnum::Value(DndAction::Copy);
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for Guest {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // What we use is there from the start or not at all.
    }
}

delegate_noop!(Guest: ignore WlSeat);
delegate_noop!(Guest: WlDataDeviceManager);
delegate_noop!(Guest: XdgActivationV1);
