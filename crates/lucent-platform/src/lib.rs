pub mod actions;
pub mod apps;
pub mod browser;
pub mod clipboard;
pub mod controls;
pub mod desktop;
pub mod detached;
pub mod files;
pub mod preview;
pub mod workflows;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Linux,
    Windows,
    Unsupported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Session {
    Wayland,
    X11,
    Windows,
    Unknown,
}

pub fn current_platform() -> Platform {
    if cfg!(target_os = "linux") {
        Platform::Linux
    } else if cfg!(target_os = "windows") {
        Platform::Windows
    } else {
        Platform::Unsupported
    }
}

pub fn current_session() -> Session {
    match current_platform() {
        Platform::Windows => Session::Windows,

        Platform::Linux => match std::env::var("XDG_SESSION_TYPE").as_deref() {
            Ok("wayland") => Session::Wayland,
            Ok("x11") => Session::X11,
            _ => Session::Unknown,
        },

        Platform::Unsupported => Session::Unknown,
    }
}

pub fn desktop_environment() -> String {
    match current_platform() {
        Platform::Linux => {
            std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_else(|_| "Unknown".into())
        }

        Platform::Windows => "Windows".into(),

        Platform::Unsupported => "Unknown".into(),
    }
}

#[cfg(target_os = "windows")]
pub mod windows_controls;

#[cfg(target_os = "windows")]
pub mod windows_clipboard;
