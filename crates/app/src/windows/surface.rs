//! The inside of the settings window, as Direct3D sees it.

use cat_gpu::{Area, Gpu, Job};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::core::{Interface, Result};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

pub struct Surface {
    chain: IDXGISwapChain1,
    size: (u32, u32),
}

impl Surface {
    pub fn new(gpu: &Gpu, window: &Window) -> std::result::Result<Self, String> {
        let handle = window.window_handle().map_err(|e| e.to_string())?;
        let RawWindowHandle::Win32(h) = handle.as_raw() else { return Err("not a window of Windows".into()) };
        let hwnd = HWND(std::ptr::with_exposed_provenance_mut(h.hwnd.get() as usize));
        Self::on(gpu, hwnd, (window.inner_size().width, window.inner_size().height)).map_err(|e| e.to_string())
    }
    fn on(gpu: &Gpu, window: HWND, (w, h): (u32, u32)) -> Result<Self> {
        let size = (w.max(1), h.max(1));
        let how = DXGI_SWAP_CHAIN_DESC1 {
            Width: size.0,
            Height: size.1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
            AlphaMode: DXGI_ALPHA_MODE_IGNORE,
            ..Default::default()
        };
        // SAFETY: the window outlives its pictures: `Pane` drops them first.
        unsafe {
            let device: IDXGIDevice1 = gpu.device().cast()?;
            // What the mouse does is seen as soon as possible.
            device.SetMaximumFrameLatency(1)?;
            let factory: IDXGIFactory2 = device.GetAdapter()?.GetParent()?;
            let chain = factory.CreateSwapChainForHwnd(gpu.device(), window, &how, None, None)?;
            _ = factory.MakeWindowAssociation(window, DXGI_MWA_NO_ALT_ENTER);
            Ok(Self { chain, size })
        }
    }

    pub fn paint(
        &mut self,
        gpu: &Gpu,
        size: (u32, u32),
        page: [f32; 4],
        jobs: &[Job<'_>],
    ) -> std::result::Result<(), String> {
        self.show(gpu, size, page, jobs).map_err(|e| e.to_string())
    }
    fn show(&mut self, gpu: &Gpu, size: (u32, u32), page: [f32; 4], jobs: &[Job<'_>]) -> Result<()> {
        // SAFETY: nobody holds on to a buffer between two pictures.
        unsafe {
            if size != self.size {
                self.chain.ResizeBuffers(0, size.0, size.1, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0))?;
                self.size = size;
            }
            let to: ID3D11Texture2D = self.chain.GetBuffer(0)?;
            gpu.draw(&to, Area::new(0, 0, size.0 as i32, size.1 as i32), Some(page), jobs)?;
            drop(to);
            self.chain.Present(1, DXGI_PRESENT(0)).ok()
        }
    }
}
