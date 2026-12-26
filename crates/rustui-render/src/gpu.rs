//! Access to the graphics processor.

use std::sync::{Arc, OnceLock};

/// A connection to the GPU: Metal on Apple systems, Vulkan on Android.
#[derive(Clone)]
pub struct Gpu {
    /// The entry to `wgpu`.
    pub instance: wgpu::Instance,
    /// The graphics card.
    pub adapter: wgpu::Adapter,
    /// Makes textures and the like.
    pub device: wgpu::Device,
    /// Takes work.
    pub queue: wgpu::Queue,
}

impl Gpu {
    /// The graphics APIs to choose from. Call this before making a surface:
    /// an Android window accepts either Vulkan or OpenGL ES, not both.
    pub fn instance() -> wgpu::Instance {
        let with = |backends| {
            let base = wgpu::InstanceDescriptor::new_without_display_handle();
            wgpu::Instance::new(wgpu::InstanceDescriptor { backends, ..base })
        };
        if cfg!(not(target_os = "android")) {
            return with(wgpu::Backends::all());
        }
        let vulkan = with(wgpu::Backends::VULKAN);
        let adapters = pollster::block_on(vulkan.enumerate_adapters(wgpu::Backends::VULKAN));
        // The Android emulator's Vulkan driver crashes on the second
        // `vkQueueSubmit`: it reads `pWaitSemaphoreValues` even when there are
        // only binary semaphores to wait for, and wgpu then leaves it null.
        let usable = adapters.iter().any(|a| !a.get_info().name.contains("GFXStream"));
        if usable { vulkan } else { with(wgpu::Backends::GL) }
    }

    /// Opens the GPU that can draw to `surface`, preferring its native API
    /// over OpenGL ES.
    pub fn open(instance: wgpu::Instance, surface: Option<&wgpu::Surface>) -> Result<Self, String> {
        let options = wgpu::RequestAdapterOptions { compatible_surface: surface, ..Default::default() };
        let adapter = pollster::block_on(instance.request_adapter(&options)).map_err(|e| e.to_string())?;
        let descriptor = wgpu::DeviceDescriptor {
            label: Some("rustui"),
            // Whatever the device offers, so older phones are not turned away.
            required_limits: adapter.limits(),
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            ..Default::default()
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&descriptor)).map_err(|e| e.to_string())?;
        // A faulty frame should not take the app down.
        device.on_uncaptured_error(Arc::new(|e| eprintln!("rustui: GPU error: {e}")));
        device.set_device_lost_callback(|reason, message| eprintln!("rustui: GPU lost ({reason:?}): {message}"));
        Ok(Gpu { instance, adapter, device, queue })
    }

    /// A GPU for drawing without a window, shared by the whole process.
    ///
    /// # Panics
    /// If the computer has none, not even one in software.
    pub fn headless() -> &'static Self {
        static GPU: OnceLock<Gpu> = OnceLock::new();
        GPU.get_or_init(|| Gpu::open(Gpu::instance(), None).expect("drawing needs a GPU"))
    }

    /// Such as "Metal, Apple M3" or "Vulkan, Adreno (TM) 740".
    pub fn name(&self) -> String {
        let info = self.adapter.get_info();
        format!("{}, {}", info.backend, info.name)
    }

    pub(crate) fn texture(&self, label: &str, (width, height): (u32, u32), format: wgpu::TextureFormat, usage: wgpu::TextureUsages) -> wgpu::Texture {
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: width.max(1), height: height.max(1), depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        })
    }
}
