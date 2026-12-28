//! What Windows tells about the screen, the mouse and the other programs.

use std::ffi::c_void;
use std::mem::size_of;

use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, eMultimedia, eRender};
use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::Win32::System::StationsAndDesktops::{
    CloseDesktop, DESKTOP_CONTROL_FLAGS, DESKTOP_READOBJECTS, OpenInputDesktop,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, GetLastInputInfo, LASTINPUTINFO};
use windows::Win32::UI::Input::{
    GetRawInputBuffer, GetRawInputData, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER, RID_INPUT,
    RIDEV_INPUTSINK, RIM_TYPEMOUSE, RegisterRawInputDevices,
};
use windows::Win32::UI::Shell::{QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState};
use windows::Win32::UI::WindowsAndMessaging::{
    CURSORINFO, GUI_INMENUMODE, GUI_POPUPMENUMODE, GUITHREADINFO, GetCursorInfo, GetCursorPos, GetForegroundWindow,
    GetGUIThreadInfo, GetSystemMetrics, GetWindowThreadProcessId, HCURSOR, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN,
    SM_SWAPBUTTON, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
};
use windows::core::Result;

/// How much a screen is zoomed: 1.5 is 150 %.
pub fn scale(p: POINT) -> f64 {
    let (mut x, mut y) = (0, 0);
    // SAFETY: both numbers live until the call returns.
    let asked =
        unsafe { GetDpiForMonitor(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), MDT_EFFECTIVE_DPI, &mut x, &mut y) };
    if asked.is_ok() && x > 0 { f64::from(x) / 96.0 } else { 1.0 }
}
/// The part of the nearest screen that isn't taken by the taskbar.
pub fn work_area(p: POINT) -> RECT {
    let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: the size of the struct is set.
    _ = unsafe { GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), &mut i) };
    i.rcWork
}
/// Left, top, width and height of all screens together.
pub fn all_screens() -> [i32; 4] {
    // SAFETY: plain questions.
    [SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN]
        .map(|m| unsafe { GetSystemMetrics(m) })
}

/// Refused on the permission screen.
pub fn pointer() -> Option<POINT> {
    let mut p = POINT::default();
    // SAFETY: there is room for one point.
    unsafe { GetCursorPos(&mut p) }.ok().map(|()| p)
}
/// The pointer that shows right now.
pub fn shown() -> Option<HCURSOR> {
    let mut c = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..Default::default() };
    // SAFETY: the size of the struct is set.
    unsafe { GetCursorInfo(&mut c) }.ok().map(|()| c.hCursor)
}
pub fn down(key: i32) -> bool {
    // SAFETY: a plain question.
    unsafe { GetAsyncKeyState(key) < 0 }
}
/// Left-handed people have the buttons the other way round.
pub fn swapped() -> bool {
    // SAFETY: a plain question.
    unsafe { GetSystemMetrics(SM_SWAPBUTTON) != 0 }
}
/// When something was last pressed or moved. Not what.
pub fn last_input() -> u32 {
    let mut i = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    // SAFETY: the size of the struct is set.
    _ = unsafe { GetLastInputInfo(&mut i) };
    i.dwTime
}
/// Whether a menu is open somewhere.
pub fn menu_open() -> bool {
    let mut g = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    // SAFETY: the size of the struct is set.
    unsafe { GetGUIThreadInfo(0, &mut g) }.is_ok() && (g.flags.0 & (GUI_INMENUMODE.0 | GUI_POPUPMENUMODE.0)) != 0
}
/// Whether a game has the whole screen for itself.
pub fn game() -> bool {
    // SAFETY: a plain question.
    unsafe { SHQueryUserNotificationState() }.is_ok_and(|s| s == QUNS_RUNNING_D3D_FULL_SCREEN)
}

/// How much of the mouse Windows lets us hear right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hearing {
    All,
    /// An administrator's program is in front. Windows hides its clicks from us.
    Administrator,
    /// The permission, lock or sign-in screen.
    Elsewhere,
}

pub struct Reach {
    we_are_administrator: bool,
    last: (u32, bool),
}
impl Reach {
    pub fn new() -> Self {
        // SAFETY: this handle to ourselves needn't be closed.
        Self { we_are_administrator: administrator(unsafe { GetCurrentProcess() }), last: (0, false) }
    }
    pub fn now(&mut self) -> Hearing {
        // SAFETY: every handle is closed once, and only if it was opened.
        unsafe {
            match OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS) {
                Ok(desk) => _ = CloseDesktop(desk),
                Err(_) => return Hearing::Elsewhere,
            }
            let mut id = 0;
            GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut id));
            if self.we_are_administrator || id == 0 {
                return Hearing::All;
            }
            if id != self.last.0 {
                let above = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id).map_or(true, |p| {
                    let yes = administrator(p);
                    _ = CloseHandle(p);
                    yes
                });
                self.last = (id, above);
            }
        }
        if self.last.1 { Hearing::Administrator } else { Hearing::All }
    }
}
/// Being refused an answer also means the program stands above us.
fn administrator(process: HANDLE) -> bool {
    let (mut token, mut e, mut n) = (HANDLE::default(), TOKEN_ELEVATION::default(), 0);
    let size = size_of::<TOKEN_ELEVATION>() as u32;
    // SAFETY: there is room for the answer, and the token is closed once.
    unsafe {
        if OpenProcessToken(process, TOKEN_QUERY, &mut token).is_err() {
            return true;
        }
        let asked = GetTokenInformation(token, TokenElevation, Some((&raw mut e).cast()), size, &mut n);
        _ = CloseHandle(token);
        asked.is_err() || e.TokenIsElevated != 0
    }
}

/// What the mouse did since the last look. Windows reports it for the whole screen. We never ask for the keyboard.
#[derive(Clone, Copy, Debug, Default)]
pub struct Heard {
    pub left: u32,
    pub right: u32,
    pub other: u32,
    pub events: u32,
    pub scroll: f64,
}
impl Heard {
    fn add(&mut self, r: &RAWINPUT) {
        if r.header.dwType != RIM_TYPEMOUSE.0 {
            return;
        }
        self.events += 1;
        // SAFETY: it is a mouse, and any bits are fine for these numbers.
        let b = unsafe { r.data.mouse.Anonymous.Anonymous };
        // Left, right and middle button down; a turned wheel, upright or sideways.
        self.left += u32::from(b.usButtonFlags & 0x1 != 0);
        self.right += u32::from(b.usButtonFlags & 0x4 != 0);
        self.other += u32::from(b.usButtonFlags & 0x10 != 0);
        if b.usButtonFlags & 0xC00 != 0 {
            self.scroll += f64::from(b.usButtonData.cast_signed()) / 120.0 * 6.0;
        }
    }
    /// One that came as a message.
    pub fn read(&mut self, l: LPARAM) {
        let mut r = RAWINPUT::default();
        let mut size = size_of::<RAWINPUT>() as u32;
        let head = size_of::<RAWINPUTHEADER>() as u32;
        // SAFETY: a mouse's report always fits, and Windows is told how much room there is.
        let got = unsafe {
            GetRawInputData(HRAWINPUT(l.0 as *mut c_void), RID_INPUT, Some((&raw mut r).cast()), &mut size, head)
        };
        if got != u32::MAX && got > 0 {
            self.add(&r);
        }
    }
    /// All that are waiting. Fast mice send thousands a second, so asking one by one would be a waste.
    pub fn read_waiting(&mut self) {
        let mut room = [RAWINPUT::default(); 64];
        for _ in 0..64 {
            let mut size = size_of_val(&room) as u32;
            // SAFETY: Windows is told how much room there is.
            let n =
                unsafe { GetRawInputBuffer(Some(room.as_mut_ptr()), &mut size, size_of::<RAWINPUTHEADER>() as u32) };
            if n == 0 || n == u32::MAX {
                break;
            }
            let mut at = room.as_ptr().cast::<u8>();
            for _ in 0..n {
                // SAFETY: Windows wrote `n` reports, each starting at a multiple of 8 after the one before.
                unsafe {
                    let r = at.cast::<RAWINPUT>().read_unaligned();
                    self.add(&r);
                    at = at.add((r.header.dwSize as usize).next_multiple_of(8));
                }
            }
        }
    }
}
/// Asks for clicks and scrolling anywhere on the screen.
pub fn listen(window: HWND) -> Result<()> {
    let mouse = RAWINPUTDEVICE { usUsagePage: 1, usUsage: 2, dwFlags: RIDEV_INPUTSINK, hwndTarget: window };
    // SAFETY: the size of the struct is right.
    unsafe { RegisterRawInputDevices(&[mouse], size_of::<RAWINPUTDEVICE>() as u32) }
}

/// The volume of the speakers.
#[derive(Default)]
pub struct Volume {
    /// The speakers can change at any time, so they are looked up again now and then.
    now: Option<IAudioEndpointVolume>,
    reads: u32,
}
impl Volume {
    /// From 0 to 1. Nothing without speakers.
    pub fn read(&mut self) -> Option<f32> {
        self.reads += 1;
        if self.now.is_none() && self.reads % 10 == 1 || self.reads.is_multiple_of(25) {
            // SAFETY: plain calls; COM is on in this thread.
            self.now = unsafe {
                let all: Result<IMMDeviceEnumerator> = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL);
                all.and_then(|a| a.GetDefaultAudioEndpoint(eRender, eMultimedia)?.Activate(CLSCTX_ALL, None)).ok()
            };
        }
        let v = self.now.as_ref()?;
        // SAFETY: plain questions.
        let answer =
            unsafe { v.GetMute().and_then(|m| if m.as_bool() { Ok(0.0) } else { v.GetMasterVolumeLevelScalar() }) };
        if answer.is_err() {
            self.now = None;
        }
        answer.ok()
    }
}
