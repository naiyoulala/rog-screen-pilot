use crate::panel::{HEIGHT, WIDTH};
use gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::{
    Foundation::{HWND, POINT},
    Graphics::{Dwm::*, Gdi::*},
    UI::{HiDpi::*, WindowsAndMessaging::*},
};

fn hwnd(window: &Window) -> HWND {
    match HasWindowHandle::window_handle(window).unwrap().as_raw() {
        RawWindowHandle::Win32(w) => w.hwnd.get() as HWND,
        _ => unreachable!(),
    }
}

pub fn visible(window: &Window) -> bool {
    unsafe { IsWindowVisible(hwnd(window)) != 0 }
}
pub fn hide(window: &Window) {
    unsafe {
        ShowWindow(hwnd(window), SW_HIDE);
    }
}

pub fn show(window: &Window, at: Option<(i32, i32)>) {
    let handle = hwnd(window);
    let (x, y) = at.unwrap_or_default();
    unsafe {
        let monitor = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as _,
            ..Default::default()
        };
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            return;
        }
        let work = info.rcWork;
        let (mut dpi, mut dy) = (96, 96);
        GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dy);
        let scaled = |v: i32| (v * dpi as i32 + 48) / 96;
        // GPUI reserves nonclient insets even on Win32 tool windows.
        let frame = GetSystemMetricsForDpi(SM_CXSIZEFRAME, dpi)
            + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi);
        let w = scaled(WIDTH) + frame * 2;
        let h = scaled(HEIGHT + 1) + frame;
        let pad = scaled(10);
        let right = (work.right - w - pad + frame).max(work.left);
        let bottom = (work.bottom - h - pad + frame).max(work.top);
        let left = if at.is_some() {
            (x - w / 2).clamp(work.left, right)
        } else {
            right
        };
        let top = if at.is_some() && y < work.top {
            work.top + pad
        } else {
            bottom
        };
        for (attribute, value) in [
            (DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND),
            (DWMWA_BORDER_COLOR, 0x00403836),
        ] {
            DwmSetWindowAttribute(handle, attribute as u32, (&value as *const i32).cast(), 4);
        }
        SetWindowPos(handle, HWND_TOPMOST, left, top, w, h, SWP_SHOWWINDOW);
        SetForegroundWindow(handle);
    }
}

pub fn error(message: &str) {
    let text: Vec<u16> = message.encode_utf16().chain(Some(0)).collect();
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            windows_sys::w!("ROG Screen Pilot"),
            MB_OK | MB_ICONERROR,
        );
    }
}
