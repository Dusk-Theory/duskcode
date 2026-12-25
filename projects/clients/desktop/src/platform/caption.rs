//! Keep native resizing, snap layouts and caption controls. Windows 11 accepts
//! explicit COLORREFs, older DWM versions can still follow dark mode.
use gpui_kit::{Hsla, Window};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

#[link(name = "dwmapi")]
unsafe extern "system" {
    fn DwmSetWindowAttribute(hwnd: isize, attr: u32, value: *const u32, size: u32) -> i32;
}

fn color(value: Hsla) -> u32 {
    let c = value.to_rgb();
    let byte = |v: f32| (v * 255.).round() as u32;
    byte(c.r) | byte(c.g) << 8 | byte(c.b) << 16
}

pub fn apply(window: &Window, frame: Hsla, text: Hsla) {
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::Win32(win) = handle.as_raw() else {
        return;
    };
    thread_local! { static LAST:std::cell::Cell<Option<(isize,u32,u32)>>=const {std::cell::Cell::new(None)}; }
    let key = (win.hwnd.get(), color(frame), color(text));
    if LAST.replace(Some(key)) == Some(key) {
        return;
    }
    for (attr, value) in [(20, u32::from(frame.l < 0.5)), (35, key.1), (36, key.2)] {
        // SAFETY: GPUI owns the live HWND and each attribute takes one DWORD.
        unsafe {
            DwmSetWindowAttribute(key.0, attr, &value, 4);
        }
    }
}
