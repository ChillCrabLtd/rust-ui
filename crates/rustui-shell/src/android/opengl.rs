//! Puts frames on the screen with OpenGL ES where wgpu would lose how transparent
//! they are, which the views of Android behind the picture need.
//!
//! wgpu takes the first configuration that EGL offers. On phones that has an alpha
//! channel, and in the emulator it does not. Then frames are drawn to a texture,
//! which a context of its own copies to the window.

use rustui_render::wgpu::{self, hal};
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

type Gles = hal::api::Gles;

#[link(name = "EGL")]
unsafe extern "C" {
    fn eglGetConfigAttrib(display: *mut c_void, config: *mut c_void, attribute: i32, value: *mut i32) -> u32;
    fn eglChooseConfig(display: *mut c_void, wanted: *const i32, configs: *mut *mut c_void, size: i32, count: *mut i32) -> u32;
    fn eglCreateContext(display: *mut c_void, config: *mut c_void, shared: *mut c_void, attributes: *const i32) -> *mut c_void;
    fn eglCreateWindowSurface(display: *mut c_void, config: *mut c_void, window: *mut c_void, attributes: *const i32) -> *mut c_void;
    fn eglMakeCurrent(display: *mut c_void, draw: *mut c_void, read: *mut c_void, context: *mut c_void) -> u32;
    fn eglSwapBuffers(display: *mut c_void, surface: *mut c_void) -> u32;
    fn eglDestroySurface(display: *mut c_void, surface: *mut c_void) -> u32;
    fn eglDestroyContext(display: *mut c_void, context: *mut c_void) -> u32;
}
#[link(name = "GLESv3")]
unsafe extern "C" {
    fn glFlush();
    fn glGenFramebuffers(count: i32, framebuffers: *mut u32);
    fn glBindFramebuffer(target: u32, framebuffer: u32);
    fn glFramebufferTexture2D(target: u32, attachment: u32, kind: u32, texture: u32, level: i32);
    fn glBlitFramebuffer(x0: i32, y0: i32, x1: i32, y1: i32, to_x0: i32, to_y0: i32, to_x1: i32, to_y1: i32, mask: u32, filter: u32);
}
const EGL_ALPHA_SIZE: i32 = 0x3021;
const EGL_BLUE_SIZE: i32 = 0x3022;
const EGL_GREEN_SIZE: i32 = 0x3023;
const EGL_RED_SIZE: i32 = 0x3024;
const EGL_SURFACE_TYPE: i32 = 0x3033;
const EGL_WINDOW_BIT: i32 = 4;
const EGL_RENDERABLE_TYPE: i32 = 0x3040;
const EGL_OPENGL_ES3_BIT: i32 = 0x40;
const EGL_CONTEXT_CLIENT_VERSION: i32 = 0x3098;
const EGL_NONE: i32 = 0x3038;
const GL_READ_FRAMEBUFFER: u32 = 0x8CA8;
const GL_DRAW_FRAMEBUFFER: u32 = 0x8CA9;
const GL_COLOR_ATTACHMENT0: u32 = 0x8CE0;
const GL_TEXTURE_2D: u32 = 0x0DE1;
const GL_COLOR_BUFFER_BIT: u32 = 0x4000;
const GL_NEAREST: u32 = 0x2600;

/// Copies frames to a window, for as long as the window exists.
pub struct Presenter {
    display: *mut c_void,
    config: *mut c_void,
    context: *mut c_void,
    window: *mut c_void,
    /// Null until there is a frame.
    surface: *mut c_void,
    framebuffer: u32,
    /// What frames are drawn to.
    texture: Option<wgpu::Texture>,
}
impl Presenter {
    /// `None` if wgpu can do it, which is the case with Vulkan and on most devices
    /// with OpenGL ES.
    pub fn new(instance: &wgpu::Instance, adapter: &wgpu::Adapter, window: &Window) -> Option<Self> {
        let RawWindowHandle::AndroidNdk(handle) = window.window_handle().ok()?.as_raw() else { return None };
        // SAFETY: nothing of wgpu is destroyed here. The display is initialised, the
        // lists end as EGL wants, and the pointers are to places of the right type.
        unsafe {
            let shared = adapter.as_hal::<Gles>()?.adapter_context().raw_context();
            let (display, own) = {
                let instance = instance.as_hal::<Gles>()?;
                (instance.raw_display().as_ptr(), instance.egl_config().as_ptr())
            };
            let mut alpha = 0;
            if eglGetConfigAttrib(display, own, EGL_ALPHA_SIZE, &raw mut alpha) != 0 && alpha > 0 {
                return None;
            }
            let wanted = [
                [EGL_RED_SIZE, 8],
                [EGL_GREEN_SIZE, 8],
                [EGL_BLUE_SIZE, 8],
                [EGL_ALPHA_SIZE, 8],
                [EGL_SURFACE_TYPE, EGL_WINDOW_BIT],
                [EGL_RENDERABLE_TYPE, EGL_OPENGL_ES3_BIT],
                [EGL_NONE, EGL_NONE],
            ];
            let (mut config, mut count) = (null_mut(), 0);
            if eglChooseConfig(display, wanted.as_ptr().cast(), &raw mut config, 1, &raw mut count) == 0 || count == 0 {
                return None;
            }
            let context = eglCreateContext(display, config, shared, [EGL_CONTEXT_CLIENT_VERSION, 3, EGL_NONE].as_ptr());
            let window = handle.a_native_window.as_ptr();
            (!context.is_null()).then_some(Presenter { display, config, context, window, surface: null_mut(), framebuffer: 0, texture: None })
        }
    }

    /// What to draw the next frame to.
    pub fn texture(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat, (width, height): (u32, u32)) -> wgpu::Texture {
        if let Some(texture) = self.texture.as_ref().filter(|t| (t.width(), t.height()) == (width, height)) {
            return texture.clone();
        }
        self.close();
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("window"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        self.texture.insert(texture).clone()
    }

    /// Shows what was drawn to the texture. False if the window does not take it.
    pub fn present(&mut self, adapter: &wgpu::Adapter) -> bool {
        let Some(texture) = &self.texture else { return false };
        let (width, height) = (texture.width() as i32, texture.height() as i32);
        // SAFETY: the contexts belong to this thread, wgpu has let go of its own when
        // the guard is dropped, and the texture lives as long as the reference to it.
        unsafe {
            let (Some(hal_adapter), Some(hal_texture)) = (adapter.as_hal::<Gles>(), texture.as_hal::<Gles>()) else { return false };
            let hal::gles::TextureInner::Texture { raw, .. } = hal_texture.inner else { return false };
            {
                let _current = hal_adapter.adapter_context().lock();
                glFlush();
            }
            if self.surface.is_null() {
                self.surface = eglCreateWindowSurface(self.display, self.config, self.window, null());
            }
            if self.surface.is_null() || eglMakeCurrent(self.display, self.surface, self.surface, self.context) == 0 {
                return false;
            }
            if self.framebuffer == 0 {
                glGenFramebuffers(1, &raw mut self.framebuffer);
            }
            glBindFramebuffer(GL_READ_FRAMEBUFFER, self.framebuffer);
            glFramebufferTexture2D(GL_READ_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, raw.0.get(), 0);
            glBindFramebuffer(GL_DRAW_FRAMEBUFFER, 0);
            glBlitFramebuffer(0, 0, width, height, 0, height, width, 0, GL_COLOR_BUFFER_BIT, GL_NEAREST);
            let shown = eglSwapBuffers(self.display, self.surface) != 0;
            eglMakeCurrent(self.display, null_mut(), null_mut(), null_mut());
            shown
        }
    }

    /// Lets go of the surface, which is made again for the next frame.
    fn close(&mut self) {
        self.texture = None;
        if !self.surface.is_null() {
            // SAFETY: it was made with this display, and is current nowhere.
            unsafe { eglDestroySurface(self.display, self.surface) };
            self.surface = null_mut();
        }
    }
}
impl Drop for Presenter {
    fn drop(&mut self) {
        self.close();
        // SAFETY: as in `close`.
        unsafe { eglDestroyContext(self.display, self.context) };
    }
}
