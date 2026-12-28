//! A place inside a window that Metal draws into.

use cat_gpu::{Gpu, Job};
use objc2::MainThreadOnly as _;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_app_kit::NSView;
use objc2_core_foundation::CGSize;
use objc2_core_graphics::{CGColorSpace, kCGColorSpaceSRGB};
use objc2_metal::{MTLCommandBuffer as _, MTLDrawable as _, MTLPixelFormat};
use objc2_quartz_core::{CAMetalDrawable as _, CAMetalLayer, CATransaction};
use winit::raw_window_handle::{HasWindowHandle as _, RawWindowHandle};
use winit::window::Window;

pub struct Surface {
    view: Retained<NSView>,
    layer: Retained<CAMetalLayer>,
}

impl Surface {
    /// For the settings.
    pub fn new(gpu: &Gpu, window: &Window) -> Result<Self, String> {
        let handle = window.window_handle().map_err(|e| e.to_string())?;
        let RawWindowHandle::AppKit(h) = handle.as_raw() else { return Err("not a window of a Mac".into()) };
        // SAFETY: the view of a window that is alive, and this is its thread.
        let view = unsafe { Retained::retain(h.ns_view.as_ptr().cast::<NSView>()) };
        Self::on(gpu, &*view.ok_or("the window has no view")?, true)
    }
    pub fn on(gpu: &Gpu, view: &NSView, opaque: bool) -> Result<Self, String> {
        view.setWantsLayer(true);
        let layer = CAMetalLayer::new();
        layer.setDevice(Some(gpu.device()));
        layer.setPixelFormat(MTLPixelFormat::BGRA8Unorm);
        layer.setFramebufferOnly(true);
        layer.setOpaque(opaque);
        // SAFETY: a constant of CoreGraphics.
        let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }));
        layer.setColorspace(space.as_deref());
        view.layer().ok_or("the window has no layer")?.addSublayer(&layer);
        Ok(Self { view: Retained::from(view), layer })
    }

    /// Shows a new picture. `page` is what is behind everything, premultiplied.
    pub fn paint(&mut self, gpu: &Gpu, size: (u32, u32), page: [f32; 4], jobs: &[Job<'_>]) -> Result<(), String> {
        debug_assert!(objc2::MainThreadMarker::new().is_some(), "{:?}", self.view.mtm());
        let (frame, want) = (self.view.bounds(), CGSize::new(size.0.into(), size.1.into()));
        if frame.size.width < 1.0 || size.0 == 0 || size.1 == 0 {
            return Ok(());
        }
        if self.layer.frame() != frame || self.layer.drawableSize() != want {
            still(|| {
                self.layer.setFrame(frame);
                self.layer.setContentsScale(want.width / frame.size.width);
                self.layer.setDrawableSize(want);
            });
        }
        // While somebody pulls at a window, its content has to change together with its edge.
        let pulled = self.view.inLiveResize();
        if self.layer.presentsWithTransaction() != pulled {
            self.layer.setPresentsWithTransaction(pulled);
        }
        // There is none while nothing can be seen. The next picture will do.
        let Some(next) = self.layer.nextDrawable() else { return Ok(()) };
        let orders = gpu.draw(&next.texture(), Some(page.map(f64::from)), jobs).ok_or("no command buffer")?;
        let shown = ProtocolObject::from_ref(&*next);
        if pulled {
            orders.commit();
            orders.waitUntilScheduled();
            next.present();
        } else {
            // Screens with 120 pictures a second get every second one.
            orders.presentDrawable_afterMinimumDuration(shown, 1.0 / 75.0);
            orders.commit();
        }
        Ok(())
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        self.layer.removeFromSuperlayer();
    }
}

/// Changes layers at once, and not little by little.
pub fn still(change: impl FnOnce()) {
    CATransaction::begin();
    CATransaction::setDisableActions(true);
    change();
    CATransaction::commit();
}
