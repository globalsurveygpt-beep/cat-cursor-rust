//! The see-through window over all screens, and what is shown on it.
//!
//! Windows' compositor puts the pictures there by itself. They stay on the graphics card all the time, and moving
//! one costs next to nothing.

use cat_core::maths::V2;
use cat_gpu::{Area, Gpu, Image, Job, View, sheet};
use windows::Win32::Foundation::{COLORREF, E_FAIL, HANDLE, HWND, POINT};
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Interface, Result, w};

use super::desk;

/// One picture on the screen.
struct Sheet {
    visual: IDCompositionVisual2,
    surface: Option<(IDCompositionSurface, i32, i32)>,
    shown: bool,
}

pub struct Screen {
    pub window: HWND,
    pub gpu: Gpu,
    device: IDCompositionDesktopDevice,
    _target: IDCompositionTarget,
    fade: IDCompositionEffectGroup,
    alpha: f32,
    trail: Sheet,
    cat: Sheet,
    extras: Option<Image>,
    /// Left, top, width and height of the window.
    pub place: [i32; 4],
}

/// Everything that is drawn at the place of the cat.
pub struct Scene<'a> {
    pub rig: Option<&'a cat_core::rig::RigFrame>,
    /// Drawn on the processor: the extras, or a whole picture character.
    pub extras: Option<&'a cat_art::Pixmap>,
    pub extras_behind: bool,
    pub view: View,
}

impl Screen {
    pub fn new(class: windows::core::PCWSTR) -> Result<Self> {
        let place @ [x, y, w, h] = desk::all_screens();
        // Clicks go through, it never gets the keyboard, and Alt+Tab doesn't list it.
        let style = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED;
        // SAFETY: the class was registered by this thread, and everything made here lives as long as the window.
        unsafe {
            let ex = style | WS_EX_NOREDIRECTIONBITMAP;
            let window =
                CreateWindowExW(ex, class, w!("Cat Cursor layer"), WS_POPUP, x, y, w, h, None, None, None, None)?;
            // Windows takes a window as large as a screen for a film or a game, and hides the taskbar. This one is none.
            _ = SetPropW(window, w!("NonRudeHWND"), Some(HANDLE(std::ptr::without_provenance_mut(1))));
            SetLayeredWindowAttributes(window, COLORREF(0), 255, LWA_ALPHA)?;
            let gpu = Gpu::new()?;
            let device: IDCompositionDesktopDevice = DCompositionCreateDevice2(gpu.device())?;
            let target = device.CreateTargetForHwnd(window, true)?;
            let new = || -> Result<Sheet> { Ok(Sheet { visual: device.CreateVisual()?, surface: None, shown: false }) };
            let (root, trail, cat) = (device.CreateVisual()?, new()?, new()?);
            root.AddVisual(&trail.visual, true, None)?;
            root.AddVisual(&cat.visual, true, &trail.visual)?;
            let fade = device.CreateEffectGroup()?;
            root.SetEffect(&fade)?;
            target.SetRoot(&root)?;
            _ = ShowWindow(window, SW_SHOWNOACTIVATE);
            Ok(Self { window, gpu, device, _target: target, fade, alpha: 1.0, trail, cat, extras: None, place })
        }
    }

    /// Follows when a screen is added, taken away or changed.
    pub fn cover_all(&mut self) {
        let now @ [x, y, w, h] = desk::all_screens();
        if now != self.place {
            self.place = now;
            // SAFETY: our own window.
            _ = unsafe { SetWindowPos(self.window, None, x, y, w, h, SWP_NOACTIVATE | SWP_NOZORDER) };
        }
    }
    /// Other always-on-top windows may have covered us.
    pub fn raise(&self) {
        raise(self.window);
    }

    pub fn fade(&mut self, alpha: f32) -> Result<()> {
        if (alpha - self.alpha).abs() < 0.002 && (alpha > 0.0) == (self.alpha > 0.0) {
            return Ok(());
        }
        self.alpha = alpha;
        // SAFETY: a plain call.
        unsafe { self.fade.SetOpacity2(alpha) }
    }

    /// Draws the cat with its extras. (x, y) is the upper left corner on the screen.
    pub fn cat(&mut self, s: &Scene<'_>, (x, y): (i32, i32)) -> Result<()> {
        let (w, h) = (s.view.area.w, s.view.area.h);
        let mut mesh = None;
        if let Some(p) = s.extras {
            let size = (p.width(), p.height());
            if self.extras.as_ref().is_none_or(|i| i.size != size) {
                self.extras = Some(self.gpu.image(size.0, size.1)?);
            }
            let image = self.extras.as_ref().ok_or(E_FAIL)?;
            self.gpu.write(image, Area::new(0, 0, size.0 as i32, size.1 as i32), p.data());
            mesh = Some((image, sheet(0.0, 0.0, size.0 as f32, size.1 as f32, 1.0)));
        }
        let mut jobs = Vec::with_capacity(2);
        if let Some(rig) = s.rig {
            jobs.push(Job::Cat { rig, view: s.view });
        }
        if let Some((image, (vertices, indices))) = &mesh {
            let job = Job::Mesh { image, vertices, indices, clip: s.view.area };
            jobs.insert(if s.extras_behind { 0 } else { jobs.len() }, job);
        }
        self.cat.draw(&self.device, &self.gpu, (w, h), &jobs)?;
        self.cat.put(x - self.place[0], y - self.place[1])
    }

    /// Draws a hero's trail. The world is the screen in points, y up.
    pub fn trail(&mut self, sparks: &[cat_core::powers::Spark], scale: f32) -> Result<()> {
        if sparks.is_empty() {
            return self.trail.hide();
        }
        let mut b = sparks[0].bounds();
        for s in &sparks[1..] {
            let c = s.bounds();
            b = [b[0].min(c[0]), b[1].min(c[1]), b[2].max(c[2]), b[3].max(c[3])];
        }
        let window = Area::new(self.place[0], self.place[1], self.place[2], self.place[3]);
        let (left, top) = ((b[0] * scale).floor() as i32, (-b[3] * scale).floor() as i32);
        let (right, bottom) = ((b[2] * scale).ceil() as i32, (-b[1] * scale).ceil() as i32);
        let seen = Area::new(left, top, right - left, bottom - top).both(window);
        if seen.is_empty() {
            return self.trail.hide();
        }
        // New surfaces are dear, so one is kept until it is too small or far too large.
        let step = |n: i32| (n + 255) / 256 * 256;
        let (w, h) = match &self.trail.surface {
            Some((_, w, h)) if *w >= seen.w && *h >= seen.h && w * h <= step(seen.w) * step(seen.h) * 4 => (*w, *h),
            _ => (step(seen.w), step(seen.h)),
        };
        let at = V2::new(seen.x as f32 / scale, -(seen.y + h) as f32 / scale);
        let view = View { area: Area::new(0, 0, w, h), scale, at };
        self.trail.draw(&self.device, &self.gpu, (w, h), &[Job::Sparks { list: sparks, view }])?;
        self.trail.put(seen.x - self.place[0], seen.y - self.place[1])
    }

    /// Hands everything over at once, so nothing is ever seen half done.
    pub fn commit(&self) -> Result<()> {
        // SAFETY: a plain call.
        unsafe { self.device.Commit() }
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        // SAFETY: our own window, made by this thread.
        _ = unsafe { DestroyWindow(self.window) };
    }
}

impl Sheet {
    fn draw(
        &mut self,
        device: &IDCompositionDesktopDevice,
        gpu: &Gpu,
        (w, h): (i32, i32),
        jobs: &[Job<'_>],
    ) -> Result<()> {
        // SAFETY: what is drawn on stays alive until `EndDraw`, and it is ended whatever happens in between.
        unsafe {
            let fits = self.surface.as_ref().is_some_and(|(_, a, b)| (*a, *b) == (w, h));
            if !fits {
                let (format, alpha) = (DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_ALPHA_MODE_PREMULTIPLIED);
                self.surface = Some((device.CreateSurface(w as u32, h as u32, format, alpha)?, w, h));
                self.shown = false;
            }
            let (surface, ..) = self.surface.as_ref().ok_or(E_FAIL)?;
            let mut at = POINT::default();
            // Windows lends a part of a larger texture.
            let to: ID3D11Texture2D = surface.BeginDraw(None, &mut at)?;
            let drawn = gpu.draw(&to, Area::new(at.x, at.y, w, h), Some([0.0; 4]), jobs);
            surface.EndDraw()?;
            drawn?;
            if !self.shown {
                self.visual.SetContent(&surface.cast::<windows::core::IUnknown>()?)?;
                self.shown = true;
            }
        }
        Ok(())
    }
    fn put(&self, x: i32, y: i32) -> Result<()> {
        // SAFETY: plain calls.
        unsafe {
            self.visual.SetOffsetX2(x as f32)?;
            self.visual.SetOffsetY2(y as f32)
        }
    }
    fn hide(&mut self) -> Result<()> {
        if self.shown {
            self.shown = false;
            self.surface = None;
            // SAFETY: a plain call.
            unsafe { self.visual.SetContent(None)? };
        }
        Ok(())
    }
}

pub fn raise(window: HWND) {
    let how = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOSENDCHANGING;
    // SAFETY: a window of ours, or none at all.
    _ = unsafe { SetWindowPos(window, Some(HWND_TOPMOST), 0, 0, 0, 0, how) };
}
