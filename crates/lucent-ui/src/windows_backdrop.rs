use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use std::ffi::c_void;

const DWMWA_SYSTEMBACKDROP_TYPE: u32 = 38;
const DWMSBT_TRANSIENTWINDOW: i32 = 3;

#[link(name = "dwmapi")]
unsafe extern "system" {
    fn DwmSetWindowAttribute(hwnd: isize, attribute: u32, value: *const c_void, size: u32) -> i32;
}

pub fn enable(window: &impl HasWindowHandle) -> bool {
    let Ok(handle) = window.window_handle() else {
        return false;
    };

    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return false;
    };

    let backdrop = DWMSBT_TRANSIENTWINDOW;

    let result = unsafe {
        DwmSetWindowAttribute(
            handle.hwnd.get(),
            DWMWA_SYSTEMBACKDROP_TYPE,
            (&backdrop as *const i32).cast(),
            std::mem::size_of::<i32>() as u32,
        )
    };

    result >= 0
}
