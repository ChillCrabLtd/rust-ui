//! Shows finished frames in the window.

use rustui_core::scene::Scene;
use rustui_render::{Gpu, Renderer, wgpu};
use std::sync::Arc;
use winit::window::Window;

/// The GPU and what it draws with, kept while windows come and go.
struct Device {
    gpu: Gpu,
    renderer: Renderer,
    format: wgpu::TextureFormat,
}

/// Draws to a window, which Android replaces whenever the app returns.
#[derive(Default)]
pub struct Screen {
    device: Option<Device>,
    window: Option<(Arc<Window>, wgpu::Surface<'static>)>,
    /// Size the surface was last configured for.
    size: Option<(u32, u32)>,
    /// Whether there is something behind the window's picture.
    see_through: bool,
    /// Shows frames where wgpu cannot do it well enough.
    #[cfg(target_os = "android")]
    presenter: Option<crate::android::opengl::Presenter>,
}

impl Screen {
    pub fn is_ready(&self) -> bool {
        self.window.is_some()
    }

    /// Connects to a window that has just appeared.
    pub fn attach(&mut self, window: Arc<Window>) -> Result<(), String> {
        let instance = self.device.as_ref().map_or_else(Gpu::instance, |d| d.gpu.instance.clone());
        let surface = instance.create_surface(window.clone()).map_err(|e| e.to_string())?;
        if self.device.is_none() {
            let gpu = Gpu::open(instance, Some(&surface))?;
            let formats = surface.get_capabilities(&gpu.adapter).formats;
            let plain = formats.iter().find(|f| matches!(f, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm));
            let format = *plain.or(formats.first()).ok_or("the window has no usable colour format")?;
            self.device = Some(Device { renderer: Renderer::new(&gpu, format), gpu, format });
        }
        #[cfg(target_os = "android")]
        if let Some(Device { gpu, .. }) = &self.device {
            self.presenter = crate::android::opengl::Presenter::new(&gpu.instance, &gpu.adapter, &window);
        }
        self.window = Some((window, surface));
        self.size = None;
        Ok(())
    }

    /// Lets go of the window, which is about to be destroyed.
    pub fn detach(&mut self) {
        #[cfg(target_os = "android")]
        drop(self.presenter.take());
        self.window = None;
    }

    /// Such as "Metal, Apple A19 GPU".
    pub fn gpu_name(&self) -> Option<String> {
        self.device.as_ref().map(|d| d.gpu.name())
    }

    /// Lets what is behind be seen where a frame has holes. Returns whether that is
    /// new.
    #[cfg(target_os = "ios")]
    pub fn set_see_through(&mut self, on: bool) -> bool {
        let new = std::mem::replace(&mut self.see_through, on) != on;
        if new {
            self.size = None;
        }
        new
    }

    /// Draws a frame and queues it for display.
    pub fn draw(&mut self, scene: &Scene, scale: f64, size: (u32, u32)) {
        let (Some(device), Some((window, surface))) = (&mut self.device, &mut self.window) else { return };
        #[cfg(target_os = "android")]
        if let Some(presenter) = &mut self.presenter {
            device.renderer.render(scene, scale, &presenter.texture(&device.gpu.device, device.format, size));
            window.pre_present_notify();
            if !presenter.present(&device.gpu.adapter) {
                eprintln!("rustui: a frame could not be shown");
            }
            return;
        }
        if self.size != Some(size) {
            configure(device, surface, size, self.see_through);
            self.size = Some(size);
        }
        use wgpu::CurrentSurfaceTexture::{Lost, Outdated, Suboptimal, Success};
        let mut frame = surface.get_current_texture();
        if matches!(frame, Lost) {
            let Ok(new) = device.gpu.instance.create_surface(window.clone()) else { return };
            *surface = new;
        }
        if matches!(frame, Outdated | Lost) {
            configure(device, surface, size, self.see_through);
            frame = surface.get_current_texture();
        }
        let (Success(frame) | Suboptimal(frame)) = frame else { return };
        device.renderer.render(scene, scale, &frame.texture);
        window.pre_present_notify();
        device.gpu.queue.present(frame);
    }
}

fn configure(device: &Device, surface: &wgpu::Surface, (width, height): (u32, u32), see_through: bool) {
    let caps = surface.get_capabilities(&device.gpu.adapter);
    let config = wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | (caps.usages & wgpu::TextureUsages::TEXTURE_BINDING),
        format: device.format,
        color_space: Default::default(),
        width,
        height,
        present_mode: wgpu::PresentMode::AutoVsync,
        desired_maximum_frame_latency: 2,
        alpha_mode: alpha_mode(&caps.alpha_modes, see_through),
        view_formats: vec![],
    };
    surface.configure(&device.gpu.device, &config);
}

/// How the window is laid over what is behind it. Android always has something
/// there: the views of the system.
fn alpha_mode(known: &[wgpu::CompositeAlphaMode], see_through: bool) -> wgpu::CompositeAlphaMode {
    use wgpu::CompositeAlphaMode::{Auto, Inherit, PostMultiplied, PreMultiplied};
    if cfg!(target_os = "android") {
        return [PreMultiplied, Inherit].into_iter().find(|m| known.contains(m)).unwrap_or(Auto);
    }
    if see_through { PostMultiplied } else { Auto }
}
