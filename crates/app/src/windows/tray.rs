//! The icon in the corner of the taskbar, and its menu.

use std::collections::HashMap;

use cat_art::still;
use cat_core::style::Style;
use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{DeleteObject, HBITMAP};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PWSTR};

use super::dib::Dib;
use super::{desk, pointer};
use crate::model::Model;

/// The message that the icon sends.
pub const TOUCHED: u32 = WM_APP + 1;

/// What was chosen from the menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pick {
    Toggle,
    Style(String),
    Yarn,
    Sounds,
    Customize,
    Quit,
}

pub struct Tray {
    window: HWND,
    icon: HICON,
    /// The style that the icon shows.
    drawn: Option<Style>,
    pictures: HashMap<String, (Style, i32, HBITMAP)>,
}

impl Tray {
    pub fn new(window: HWND) -> Self {
        Self { window, icon: HICON::default(), drawn: None, pictures: HashMap::new() }
    }
    fn data(&self) -> NOTIFYICONDATAW {
        let mut d = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.window,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP,
            uCallbackMessage: TOUCHED,
            hIcon: self.icon,
            ..Default::default()
        };
        for (to, c) in d.szTip.iter_mut().zip("Cat Cursor".encode_utf16()) {
            *to = c;
        }
        d
    }
    /// The icon follows the chosen style.
    pub fn draw(&mut self, s: &Style) {
        if self.drawn.as_ref() == Some(s) {
            return;
        }
        // SAFETY: the old icon is destroyed after the taskbar has the new one.
        unsafe {
            let px = GetSystemMetrics(SM_CXSMICON).max(16) as u32;
            let Ok(new) = pointer::icon(&still::head(s, px), None) else { return };
            let old = std::mem::replace(&mut self.icon, new);
            if self.drawn.is_none() || !Shell_NotifyIconW(NIM_MODIFY, &self.data()).as_bool() {
                self.show();
            }
            if !old.is_invalid() {
                _ = DestroyIcon(old);
            }
        }
        self.drawn = Some(s.clone());
    }
    /// Puts the icon there. Also needed when the taskbar was started anew.
    pub fn show(&self) {
        let mut d = self.data();
        // SAFETY: the data lives until the calls return.
        unsafe {
            _ = Shell_NotifyIconW(NIM_ADD, &d);
            d.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            _ = Shell_NotifyIconW(NIM_SETVERSION, &d);
        }
    }

    /// Opens the menu and waits until something is chosen.
    pub fn menu(&mut self, at: POINT, m: &Model, has_yarn: bool) -> Option<Pick> {
        let scale = desk::scale(at);
        let mut picks = Vec::new();
        // SAFETY: the menu is destroyed after it was closed, together with the one inside of it.
        unsafe {
            let (all, styles) = (CreatePopupMenu().ok()?, CreatePopupMenu().ok()?);
            let mut add = |menu: HMENU, text: &str, pick: Pick| {
                picks.push(pick);
                let mut text = HSTRING::from(text.replace('&', "&&")).to_vec();
                text.push(0);
                (menu, text, picks.len() as u32)
            };
            let put = |(menu, mut text, id): (HMENU, Vec<u16>, u32), state: MENU_ITEM_STATE, picture: HBITMAP| {
                let item = MENUITEMINFOW {
                    cbSize: size_of::<MENUITEMINFOW>() as u32,
                    fMask: MIIM_STRING | MIIM_ID | MIIM_STATE | MIIM_BITMAP,
                    fState: state,
                    wID: id,
                    dwTypeData: PWSTR(text.as_mut_ptr()),
                    hbmpItem: picture,
                    ..Default::default()
                };
                _ = InsertMenuItemW(menu, u32::MAX, true, &item);
            };
            let line = |menu: HMENU| _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let ticked = |yes: bool| if yes { MFS_CHECKED } else { MFS_ENABLED };
            let (none, t) = (HBITMAP::default(), |key: &'static str| m.lang.text(key).to_owned());

            let on = m.set.enabled;
            let first = format!("{}\tCtrl+Alt+Shift+C", t(if on { "menu.off" } else { "menu.on" }));
            put(add(all, &first, Pick::Toggle), MFS_ENABLED, none);
            line(all);
            let now = m.library.current().id.clone();
            let list: Vec<Style> = m.library.all().cloned().collect();
            for s in &list {
                let picture = self.picture(s, (28.0 * scale) as i32);
                put(add(styles, m.title(s), Pick::Style(s.id.clone())), ticked(s.id == now), picture);
            }
            let title = HSTRING::from(t("menu.style").replace('&', "&&"));
            _ = AppendMenuW(all, MF_POPUP, styles.0 as usize, &title);
            let yarn = t(if has_yarn { "menu.yarnAway" } else { "menu.yarnThrow" });
            put(add(all, &yarn, Pick::Yarn), if on { MFS_ENABLED } else { MFS_DISABLED }, none);
            put(add(all, &t("menu.sounds"), Pick::Sounds), ticked(m.set.sounds), none);
            line(all);
            put(add(all, &t("menu.customize"), Pick::Customize), MFS_ENABLED, none);
            put(add(all, &t("menu.quit"), Pick::Quit), MFS_ENABLED, none);

            // Without this, the menu would stay when somebody clicks elsewhere.
            _ = SetForegroundWindow(self.window);
            let how = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON;
            let id = TrackPopupMenuEx(all, how.0, at.x, at.y, self.window, None).0;
            _ = PostMessageW(Some(self.window), WM_NULL, WPARAM(0), LPARAM(0));
            _ = DestroyMenu(all);
            usize::try_from(id - 1).ok().and_then(|i| picks.get(i).cloned())
        }
    }

    /// A style's picture for the menu. They are kept, so the menu opens at once the next time.
    fn picture(&mut self, s: &Style, px: i32) -> HBITMAP {
        if let Some((_, _, hit)) = self.pictures.get(&s.id).filter(|(old, n, _)| old == s && *n == px) {
            return *hit;
        }
        let new = Dib::from(&still::thumb(s, px as u32)).map(Dib::into_bitmap).unwrap_or_default();
        if let Some((_, _, old)) = self.pictures.insert(s.id.clone(), (s.clone(), px, new)) {
            // SAFETY: no menu is open, so nobody uses it any more.
            _ = unsafe { DeleteObject(old.into()) };
        }
        new
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        // SAFETY: the icon is ours, and destroyed after the taskbar has let go of it.
        unsafe {
            _ = Shell_NotifyIconW(NIM_DELETE, &self.data());
            _ = DestroyIcon(self.icon);
        }
    }
}
