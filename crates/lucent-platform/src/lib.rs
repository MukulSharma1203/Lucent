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
    Unsupported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Session {
    Wayland,
    X11,
    Unknown,
}

pub fn current_platform() -> Platform {
    if cfg!(target_os = "linux") {
        Platform::Linux
    } else {
        Platform::Unsupported
    }
}

pub fn current_session() -> Session {
    match current_platform() {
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

        Platform::Unsupported => "Unknown".into(),
    }
}
