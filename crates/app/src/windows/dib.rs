//! Pictures as Windows' older parts want them.

use windows::Win32::Graphics::Gdi::*;
use windows::core::Result;

/// A picture that both we and GDI can draw on. BGRA, y down.
pub struct Dib {
    pub dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    size: usize,
}

impl Dib {
    pub fn new(w: i32, h: i32) -> Result<Self> {
        let head = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        };
        let (how, mut bits) = (BITMAPINFO { bmiHeader: head, ..Default::default() }, std::ptr::null_mut());
        // SAFETY: the description lives until the call returns.
        unsafe {
            let dc = CreateCompatibleDC(None);
            let bitmap = CreateDIBSection(Some(dc), &how, DIB_RGB_COLORS, &mut bits, None, 0).inspect_err(|_| {
                _ = DeleteDC(dc);
            })?;
            let old = SelectObject(dc, bitmap.into());
            Ok(Self { dc, bitmap, old, bits: bits.cast(), size: w as usize * h as usize * 4 })
        }
    }
    pub fn from(p: &cat_art::Pixmap) -> Result<Self> {
        let mut d = Self::new(p.width() as i32, p.height() as i32)?;
        d.pixels().copy_from_slice(p.data());
        swap(d.pixels());
        Ok(d)
    }
    pub fn pixels(&mut self) -> &mut [u8] {
        // SAFETY: the bitmap is as large as it was ordered, and GDI has finished drawing on it.
        unsafe {
            _ = GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, self.size)
        }
    }
    /// Only the bitmap, which has to be deleted by whoever gets it.
    pub fn into_bitmap(mut self) -> HBITMAP {
        std::mem::take(&mut self.bitmap)
    }
}
impl Drop for Dib {
    fn drop(&mut self) {
        // SAFETY: both are ours, and nobody else uses them.
        unsafe {
            SelectObject(self.dc, self.old);
            if !self.bitmap.is_invalid() {
                _ = DeleteObject(self.bitmap.into());
            }
            _ = DeleteDC(self.dc);
        }
    }
}

/// RGBA to BGRA, or back.
pub fn swap(pixels: &mut [u8]) {
    pixels.as_chunks_mut::<4>().0.iter_mut().for_each(|c| c.swap(0, 2));
}
