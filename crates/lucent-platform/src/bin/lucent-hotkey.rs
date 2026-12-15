#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

#[cfg(target_os = "windows")]
mod launcher {
    use std::{
        ffi::c_void,
        io::Write,
        os::windows::process::CommandExt,
        process::{Child, Command, Stdio},
        ptr,
    };

    const MOD_ALT: u32 = 0x0001;
    const MOD_NOREPEAT: u32 = 0x4000;

    const VK_SPACE: u32 = 0x20;
    const WM_HOTKEY: u32 = 0x0312;

    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    struct Message {
        hwnd: *mut c_void,
        message: u32,
        wparam: usize,
        lparam: isize,
        time: u32,
        point: Point,
        private: u32,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn RegisterHotKey(hwnd: *mut c_void, id: i32, modifiers: u32, key: u32) -> i32;

        fn UnregisterHotKey(hwnd: *mut c_void, id: i32) -> i32;

        fn GetMessageW(message: *mut Message, hwnd: *mut c_void, minimum: u32, maximum: u32)
        -> i32;

        fn MessageBoxW(hwnd: *mut c_void, text: *const u16, caption: *const u16, flags: u32)
        -> i32;

        fn SetForegroundWindow(hwnd: *mut c_void) -> i32;

        fn AllowSetForegroundWindow(process_id: u32) -> i32;
    }

    fn show_error(message: &str) {
        let title: Vec<u16> = "Lucent".encode_utf16().chain(std::iter::once(0)).collect();

        let message: Vec<u16> = message.encode_utf16().chain(std::iter::once(0)).collect();

        unsafe {
            MessageBoxW(ptr::null_mut(), message.as_ptr(), title.as_ptr(), 0x10);
        }
    }

    fn toggle(window: &mut Option<Child>) {
        if let Some(child) = window.as_mut() {
            match child.try_wait() {
                Ok(None) => {
                    if let Some(stdin) = child.stdin.as_mut() {
                        let _ = stdin.write_all(b"C");

                        let _ = stdin.flush();
                    }

                    return;
                }

                Ok(Some(_)) => {}

                Err(error) => {
                    show_error(&error.to_string());

                    return;
                }
            }
        }

        *window = None;

        let executable = match std::env::current_exe() {
            Ok(path) => path.with_file_name("lucent.exe"),

            Err(error) => {
                show_error(&error.to_string());

                return;
            }
        };

        if !executable.is_file() {
            show_error("lucent.exe is missing from the installation folder.");

            return;
        }

        match Command::new(executable)
            .arg("--window")
            .creation_flags(0x08000000)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(child) => {
                unsafe {
                    AllowSetForegroundWindow(child.id());
                }

                *window = Some(child);
            }

            Err(error) => {
                show_error(&error.to_string());
            }
        }
    }

    pub fn run() {
        let registered =
            unsafe { RegisterHotKey(ptr::null_mut(), 1, MOD_ALT | MOD_NOREPEAT, VK_SPACE) };

        if registered == 0 {
            show_error(
                "Alt + Space is already in use. \
                 Close another launcher using this shortcut.",
            );

            return;
        }

        std::thread::spawn(|| {
            lucent_platform::windows_clipboard::monitor();
        });

        let mut window: Option<Child> = None;

        let mut message: Message = unsafe { std::mem::zeroed() };

        loop {
            let result = unsafe { GetMessageW(&mut message, ptr::null_mut(), 0, 0) };

            if result <= 0 {
                break;
            }

            if message.message == WM_HOTKEY && message.wparam == 1 {
                toggle(&mut window);
            }
        }

        unsafe {
            UnregisterHotKey(ptr::null_mut(), 1);
        }

        if let Some(mut child) = window {
            if let Some(stdin) = child.stdin.as_mut() {
                let _ = stdin.write_all(b"C");
            }
        }
    }
}

#[cfg(target_os = "windows")]
fn main() {
    launcher::run();
}

#[cfg(not(target_os = "windows"))]
fn main() {}
