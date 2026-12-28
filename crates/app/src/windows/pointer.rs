//! Swaps Windows' arrow for a dot, or for nothing. Text, hand and resize pointers carry meaning, so those stay.

use std::sync::{Mutex, PoisonError};

use cat_art::canvas::{Canvas, Ink, Shape, blank};
use windows::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::Result;

use super::dib::{Dib, swap};

/// The arrow, and the arrow with a spinner.
const BOTH: [SYSTEM_CURSOR_ID; 2] = [OCR_NORMAL, OCR_APPSTARTING];
static CHANGED: Mutex<bool> = Mutex::new(false);

pub fn replace(dot: bool, scale: f64) {
    let mut changed = CHANGED.lock().unwrap_or_else(PoisonError::into_inner);
    for id in BOTH {
        // SAFETY: Windows takes over the pointer it is given, so it is only destroyed when it was refused.
        unsafe {
            if let Ok(c) = make(dot, scale)
                && SetSystemCursor(HCURSOR(c.0), id).is_err()
            {
                _ = DestroyIcon(c);
            }
        }
    }
    *changed = true;
}

/// Gives the user's own set back. `force` also does it when this copy of the app didn't change anything.
pub fn restore(force: bool) {
    let mut changed = CHANGED.lock().unwrap_or_else(PoisonError::into_inner);
    if *changed || force {
        // SAFETY: reloads the pointers, and needs nothing for that.
        _ = unsafe { SystemParametersInfoW(SPI_SETCURSORS, 0, None, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
        *changed = false;
    }
}

fn make(dot: bool, scale: f64) -> Result<HICON> {
    // SAFETY: a plain question.
    let n = unsafe { GetSystemMetrics(SM_CXCURSOR) }.max(32);
    let mut p = blank(n as u32, n as u32);
    if dot {
        let (m, s) = (n as f32 / 2.0, scale as f32);
        let mut c = Canvas::new(p.as_mut());
        c.fill(&Shape::circle(m, m, 4.5 * s), Ink::WHITE);
        c.fill(&Shape::circle(m, m, 3.0 * s), Ink::hex("404040"));
    }
    icon(&p, Some((n as u32 / 2, n as u32 / 2)))
}

/// An icon, or with a hot spot a pointer, from a picture.
pub fn icon(p: &cat_art::Pixmap, spot: Option<(u32, u32)>) -> Result<HICON> {
    let (w, h) = (p.width() as i32, p.height() as i32);
    let mut pixels = p.data().to_vec();
    swap(&mut pixels);
    // The mask only counts where there is no alpha. It is one bit for each pixel, in rows of two bytes.
    let mask = vec![0xFFu8; ((w + 15) / 16 * 2 * h) as usize];
    // SAFETY: both bitmaps get as many bytes as they need, and are deleted after they were copied into the icon.
    unsafe {
        let mask = CreateBitmap(w, h, 1, 1, Some(mask.as_ptr().cast()));
        let color = CreateBitmap(w, h, 1, 32, Some(pixels.as_ptr().cast()));
        let (x, y) = spot.unwrap_or_default();
        let how = ICONINFO { fIcon: spot.is_none().into(), xHotspot: x, yHotspot: y, hbmMask: mask, hbmColor: color };
        let made = CreateIconIndirect(&how);
        _ = DeleteObject(mask.into());
        _ = DeleteObject(color.into());
        made
    }
}

/// What the arrow looks like right now, as a number. For the tests.
pub fn fingerprint() -> u64 {
    const N: i32 = 64;
    let Ok(mut d) = Dib::new(N, N) else { return 0 };
    // SAFETY: the arrow belongs to Windows and always exists.
    unsafe {
        if let Ok(arrow) = LoadCursorW(None, IDC_ARROW) {
            _ = DrawIconEx(d.dc, 0, 0, HICON(arrow.0), N, N, 0, None, DI_NORMAL);
        }
    }
    d.pixels().iter().fold(17, |h, p| h.wrapping_mul(31).wrapping_add(u64::from(*p)))
}
