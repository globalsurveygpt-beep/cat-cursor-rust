//! DirectWrite, Direct2D and the Windows Imaging Component.

use std::path::Path;
use std::ptr::null;
use std::sync::{Arc, Mutex, MutexGuard, Once, PoisonError};

use tiny_skia::{IntSize, PathBuilder, Pixmap};
use windows::Win32::Foundation::{E_INVALIDARG, GENERIC_READ};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoIncrementMTAUsage};
use windows::core::{BOOL, HSTRING, IUnknown, Ref, Result, implement, w};
use windows_numerics::Vector2;

use crate::canvas::{Shape, blank};
use crate::text::SIZE;

/// The hand-written font only knows European letters. For others we choose, so that the shout stays bold.
fn font(s: &str, code: &str) -> &'static [&'static str] {
    for c in s.chars() {
        return match c as u32 {
            0x3040..0x3100 => &["Yu Gothic UI"],
            0x2E80..0xA000 | 0xFF00..0xFFEF if code.starts_with("ja") => &["Yu Gothic UI"],
            0x2E80..0xA000 | 0xFF00..0xFFEF if code.contains("Hant") || code.contains("TW") => &["Microsoft JhengHei"],
            0x2E80..0xA000 | 0xFF00..0xFFEF => &["Microsoft YaHei"],
            0xAC00..0xD7B0 => &["Malgun Gothic"],
            0x0900..0x0E00 => &["Nirmala UI"],
            0x0E00..0x0F00 => &["Leelawadee UI"],
            _ => continue,
        };
    }
    &["Comic Sans MS", "Segoe Print", "Segoe UI Black", "Segoe UI"]
}

/// An outline that is being written down. COM classes have to be safe to share, although nobody shares these.
type Writing = Arc<Mutex<PathBuilder>>;
fn open(w: &Writing) -> MutexGuard<'_, PathBuilder> {
    w.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Collects outlines. Glyphs come with their own origin, so everything is moved while it is written down.
#[implement(ID2D1SimplifiedGeometrySink)]
struct Pen {
    to: Writing,
    at: (f32, f32),
}
impl ID2D1SimplifiedGeometrySink_Impl for Pen_Impl {
    fn SetFillMode(&self, _: D2D1_FILL_MODE) {}
    fn SetSegmentFlags(&self, _: D2D1_PATH_SEGMENT) {}
    fn BeginFigure(&self, p: &Vector2, _: D2D1_FIGURE_BEGIN) {
        open(&self.to).move_to(self.at.0 + p.x, self.at.1 + p.y);
    }
    fn AddLines(&self, points: *const Vector2, n: u32) {
        let ((x, y), mut to) = (self.at, open(&self.to));
        // SAFETY: DirectWrite passes `n` points.
        for p in unsafe { list(points, n) } {
            to.line_to(x + p.x, y + p.y);
        }
    }
    fn AddBeziers(&self, curves: *const D2D1_BEZIER_SEGMENT, n: u32) {
        let ((x, y), mut to) = (self.at, open(&self.to));
        // SAFETY: DirectWrite passes `n` curves.
        for c in unsafe { list(curves, n) } {
            let (a, b, d) = (c.point1, c.point2, c.point3);
            to.cubic_to(x + a.x, y + a.y, x + b.x, y + b.y, x + d.x, y + d.y);
        }
    }
    fn EndFigure(&self, _: D2D1_FIGURE_END) {
        open(&self.to).close();
    }
    fn Close(&self) -> Result<()> {
        Ok(())
    }
}
/// # Safety
/// `p` must point to `n` valid values, or `n` must be 0.
unsafe fn list<'a, T>(p: *const T, n: u32) -> &'a [T] {
    if n == 0 || p.is_null() {
        return &[];
    }
    // SAFETY: promised by the caller.
    unsafe { std::slice::from_raw_parts(p, n as usize) }
}

/// Gets the laid out text from DirectWrite, run by run.
#[implement(IDWriteTextRenderer)]
struct Runs(Writing);
impl IDWritePixelSnapping_Impl for Runs_Impl {
    fn IsPixelSnappingDisabled(&self, _: *const core::ffi::c_void) -> Result<BOOL> {
        Ok(true.into())
    }
    fn GetCurrentTransform(&self, _: *const core::ffi::c_void, to: *mut DWRITE_MATRIX) -> Result<()> {
        let same = DWRITE_MATRIX { m11: 1.0, m22: 1.0, ..Default::default() };
        // SAFETY: DirectWrite passes room for one matrix.
        unsafe { to.write(same) };
        Ok(())
    }
    fn GetPixelsPerDip(&self, _: *const core::ffi::c_void) -> Result<f32> {
        Ok(1.0)
    }
}
impl IDWriteTextRenderer_Impl for Runs_Impl {
    fn DrawGlyphRun(
        &self,
        _: *const core::ffi::c_void,
        x: f32,
        y: f32,
        _: DWRITE_MEASURING_MODE,
        run: *const DWRITE_GLYPH_RUN,
        _: *const DWRITE_GLYPH_RUN_DESCRIPTION,
        _: Ref<IUnknown>,
    ) -> Result<()> {
        // SAFETY: DirectWrite passes one valid run, and its arrays are as long as `glyphCount`.
        unsafe {
            let r = &*run;
            let face = r.fontFace.as_ref().ok_or(windows::core::Error::from(E_INVALIDARG))?;
            let pen: ID2D1SimplifiedGeometrySink = Pen { to: self.0.clone(), at: (x, y) }.into();
            let (advances, offsets) = (Some(r.glyphAdvances), Some(r.glyphOffsets));
            let (sideways, right_to_left) = (r.isSideways.as_bool(), r.bidiLevel % 2 == 1);
            face.GetGlyphRunOutline(
                r.fontEmSize,
                r.glyphIndices,
                advances,
                offsets,
                r.glyphCount,
                sideways,
                right_to_left,
                &pen,
            )
        }
    }
    fn DrawUnderline(
        &self,
        _: *const core::ffi::c_void,
        _: f32,
        _: f32,
        _: *const DWRITE_UNDERLINE,
        _: Ref<IUnknown>,
    ) -> Result<()> {
        Ok(())
    }
    fn DrawStrikethrough(
        &self,
        _: *const core::ffi::c_void,
        _: f32,
        _: f32,
        _: *const DWRITE_STRIKETHROUGH,
        _: Ref<IUnknown>,
    ) -> Result<()> {
        Ok(())
    }
    fn DrawInlineObject(
        &self,
        _: *const core::ffi::c_void,
        _: f32,
        _: f32,
        _: Ref<IDWriteInlineObject>,
        _: BOOL,
        _: BOOL,
        _: Ref<IUnknown>,
    ) -> Result<()> {
        Ok(())
    }
}

pub(crate) fn outline(s: &str, code: &str) -> Shape {
    let made = || -> Result<Shape> {
        // SAFETY: plain calls into DirectWrite with values that live until the call returns.
        unsafe {
            let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let mut fonts = None;
            write.GetSystemFontCollection(&mut fonts, false)?;
            let there = |name: &str| {
                let (mut at, mut found) = (0, BOOL(0));
                let asked = fonts.as_ref().map(|f| f.FindFamilyName(&HSTRING::from(name), &mut at, &mut found));
                asked.is_some_and(|r| r.is_ok()) && found.as_bool()
            };
            let name = font(s, code).iter().copied().find(|n| there(n)).unwrap_or("Segoe UI");
            let (normal, wide) = (DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL);
            let (name, code) = (HSTRING::from(name), HSTRING::from(code));
            let format = write.CreateTextFormat(&name, None, DWRITE_FONT_WEIGHT_BOLD, normal, wide, SIZE, &code)?;
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            let text: Vec<u16> = s.encode_utf16().collect();
            let layout = write.CreateTextLayout(&text, &format, 1e5, 1e4)?;
            let path = Writing::default();
            let runs: IDWriteTextRenderer = Runs(path.clone()).into();
            layout.Draw(None, &runs, 0.0, 0.0)?;
            Ok(Shape(std::mem::take(&mut *open(&path)).finish()))
        }
    };
    made().unwrap_or(Shape(None))
}

/// Emoji have several colours, which only Direct2D can put together.
pub(crate) fn emoji(s: &str, n: u32, size: f32) -> Pixmap {
    let made = || -> Result<Pixmap> {
        let wic = imaging()?;
        // SAFETY: plain calls into Direct2D with values that live until the call returns.
        unsafe {
            let bitmap = wic.CreateBitmap(n, n, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)?;
            let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let pixels =
                D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED };
            let how =
                D2D1_RENDER_TARGET_PROPERTIES { pixelFormat: pixels, dpiX: 96.0, dpiY: 96.0, ..Default::default() };
            let to = d2d.CreateWicBitmapRenderTarget(&bitmap, &how)?;
            let (normal, wide) = (DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL);
            let (name, weight) = (w!("Segoe UI Emoji"), DWRITE_FONT_WEIGHT_NORMAL);
            let format = write.CreateTextFormat(name, None, weight, normal, wide, size, w!("en-us"))?;
            format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
            format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            let brush = to.CreateSolidColorBrush(&D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 1.0 }, None)?;
            let area = D2D_RECT_F { left: -100.0, top: 0.0, right: n as f32 + 100.0, bottom: n as f32 };
            let text: Vec<u16> = s.encode_utf16().collect();
            to.BeginDraw();
            to.Clear(None);
            let (colour, natural) = (D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, DWRITE_MEASURING_MODE_NATURAL);
            to.DrawText(&text, &format, &area, &brush, colour, natural);
            to.EndDraw(None, None)?;
            let mut data = vec![0; (n * n * 4) as usize];
            bitmap.CopyPixels(null(), n * 4, &mut data)?;
            swap(&mut data);
            pixmap(data, n, n)
        }
    };
    made().unwrap_or_else(|_| blank(n, n))
}

pub(crate) fn picture(file: &Path) -> Option<Pixmap> {
    let made = || -> Result<Pixmap> {
        let wic = imaging()?;
        // SAFETY: plain calls into WIC with values that live until the call returns.
        unsafe {
            let (name, once) = (HSTRING::from(file), WICDecodeMetadataCacheOnDemand);
            let frame = wic.CreateDecoderFromFilename(&name, None, GENERIC_READ, once)?.GetFrame(0)?;
            let (mut w, mut h) = (0, 0);
            frame.GetSize(&mut w, &mut h)?;
            // A photo is far larger than a sticker ever is.
            let k = (1200.0 / f64::from(w.max(h).max(1))).min(1.0);
            let (w, h) = (((f64::from(w) * k) as u32).max(1), ((f64::from(h) * k) as u32).max(1));
            let small = wic.CreateBitmapScaler()?;
            small.Initialize(&frame, w, h, WICBitmapInterpolationModeFant)?;
            let (rgba, none, custom) =
                (&GUID_WICPixelFormat32bppPRGBA, WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom);
            let plain = wic.CreateFormatConverter()?;
            plain.Initialize(&small, rgba, none, None, 0.0, custom)?;
            let mut data = vec![0; w as usize * h as usize * 4];
            plain.CopyPixels(null(), w * 4, &mut data)?;
            pixmap(data, w, h)
        }
    };
    made().ok()
}

fn imaging() -> Result<IWICImagingFactory> {
    static COM: Once = Once::new();
    // SAFETY: COM stays on for the whole life of the app, for threads that didn't choose anything themselves.
    COM.call_once(|| _ = unsafe { CoIncrementMTAUsage() });
    // SAFETY: a plain call.
    unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
}
fn swap(data: &mut [u8]) {
    data.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p.swap(0, 2));
}
fn pixmap(mut data: Vec<u8>, w: u32, h: u32) -> Result<Pixmap> {
    // Never let a colour be stronger than its alpha, whatever a file says.
    for p in data.as_chunks_mut::<4>().0 {
        let a = p[3];
        p[..3].iter_mut().for_each(|c| *c = (*c).min(a));
    }
    let size = IntSize::from_wh(w, h).ok_or(windows::core::Error::from(E_INVALIDARG))?;
    Pixmap::from_vec(data, size).ok_or(E_INVALIDARG.into())
}
