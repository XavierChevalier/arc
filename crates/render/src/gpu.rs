//! The graphics device, and how it is chosen.

use std::sync::{Arc, Mutex, PoisonError};
use thiserror::Error;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AdapterChoice {
    /// The adapter that saves the battery, if there are several.
    #[default]
    Hardware,
    /// A rasteriser running on the processor. Slower, but the same everywhere: references of
    /// golden images are made with it.
    Software,
}

#[derive(Debug, Error)]
pub enum GpuError {
    #[error("no graphics adapter fits: {0}")]
    NoAdapter(String),
    #[error("the graphics adapter refused to open a device: {0}")]
    NoDevice(String),
    #[error("the window cannot be drawn to: {0}")]
    NoSurface(String),
}

/// What went wrong on the device since it was opened. Errors are reported by the driver at any
/// time, on any thread.
#[derive(Clone, Debug, Default)]
pub(crate) struct Health(Arc<Mutex<Incidents>>);

#[derive(Debug, Default)]
struct Incidents {
    lost: Option<String>,
    error: Option<String>,
}

impl Health {
    pub(crate) fn lost(&self) -> Option<String> {
        self.read(|incidents| incidents.lost.clone())
    }

    /// The first error since the last call.
    pub(crate) fn take_error(&self) -> Option<String> {
        self.read(|incidents| incidents.error.take())
    }

    fn read<T>(&self, look: impl FnOnce(&mut Incidents) -> T) -> T {
        look(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn watch(&self, device: &wgpu::Device) {
        let health = self.clone();
        device.set_device_lost_callback(move |reason, message| {
            health.read(|incidents| incidents.lost = Some(format!("{reason:?}: {message}")));
        });
        let health = self.clone();
        // Without a handler, an error of the driver would abort the browser.
        device.on_uncaptured_error(Arc::new(move |error: wgpu::Error| {
            health.read(|incidents| {
                incidents.error.get_or_insert_with(|| error.to_string());
            });
        }));
    }
}

/// An open graphics device, shared by the windows and the renderer.
#[derive(Clone, Debug)]
pub struct Gpu {
    pub(crate) instance: wgpu::Instance,
    pub(crate) adapter: wgpu::Adapter,
    pub(crate) device: wgpu::Device,
    pub(crate) queue: wgpu::Queue,
    pub(crate) health: Health,
}

impl Gpu {
    /// Opens a device without any window.
    pub fn headless(choice: AdapterChoice) -> Result<Self, GpuError> {
        let descriptor = wgpu::InstanceDescriptor::new_without_display_handle_from_env();
        let instance = wgpu::Instance::new(descriptor);
        let adapter = match choice {
            AdapterChoice::Hardware => request_adapter(&instance, None)?,
            AdapterChoice::Software => software_adapter(&instance)?,
        };
        Self::open(instance, adapter)
    }

    /// Opens a device able to draw on `surface`.
    pub(crate) fn for_surface(
        instance: wgpu::Instance,
        surface: &wgpu::Surface<'static>,
    ) -> Result<Self, GpuError> {
        let adapter = request_adapter(&instance, Some(surface))?;
        Self::open(instance, adapter)
    }

    fn open(instance: wgpu::Instance, adapter: wgpu::Adapter) -> Result<Self, GpuError> {
        // The lowest common limits are enough, except for the size of windows on large screens.
        let limits = wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits());
        let descriptor = wgpu::DeviceDescriptor {
            label: Some("solstice"),
            required_limits: limits,
            ..wgpu::DeviceDescriptor::default()
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&descriptor))
            .map_err(|error| GpuError::NoDevice(error.to_string()))?;
        let health = Health::default();
        health.watch(&device);
        Ok(Self {
            instance,
            adapter,
            device,
            queue,
            health,
        })
    }

    /// Why the device stopped working, if it did. Nothing made from it is usable any more: the
    /// application must open another one and rebuild its renderer, surfaces and pictures.
    pub fn lost(&self) -> Option<String> {
        self.health.lost()
    }

    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }

    /// Name and kind of the adapter, for diagnostics.
    pub fn description(&self) -> String {
        let info = self.adapter.get_info();
        format!("{} ({:?}, {:?})", info.name, info.device_type, info.backend)
    }

    /// Whether frames are drawn by the processor.
    pub fn is_software(&self) -> bool {
        self.adapter.get_info().device_type == wgpu::DeviceType::Cpu
    }
}

fn request_adapter(
    instance: &wgpu::Instance,
    surface: Option<&wgpu::Surface<'static>>,
) -> Result<wgpu::Adapter, GpuError> {
    let options = wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::LowPower,
        compatible_surface: surface,
        ..wgpu::RequestAdapterOptions::default()
    };
    pollster::block_on(instance.request_adapter(&options))
        .map_err(|error| GpuError::NoAdapter(error.to_string()))
}

fn software_adapter(instance: &wgpu::Instance) -> Result<wgpu::Adapter, GpuError> {
    pollster::block_on(instance.enumerate_adapters(wgpu::Backends::VULKAN))
        .into_iter()
        .find(|adapter| adapter.get_info().device_type == wgpu::DeviceType::Cpu)
        .ok_or_else(|| GpuError::NoAdapter("no software rasteriser is installed".into()))
}
