use std::{path::Path, process::Command};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Desktop {
    Gnome,
    Kde,
    Cinnamon,
    Xfce,
    Mate,
    Hyprland,
    Sway,
    Windows,
    Unknown,
}

pub fn current() -> Desktop {
    if cfg!(target_os = "windows") {
        return Desktop::Windows;
    }

    let desktop = format!(
        "{} {}",
        std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default(),
        std::env::var("DESKTOP_SESSION").unwrap_or_default(),
    )
    .to_lowercase();

    if desktop.contains("cinnamon") {
        Desktop::Cinnamon
    } else if desktop.contains("gnome") || desktop.contains("ubuntu") {
        Desktop::Gnome
    } else if desktop.contains("kde") || desktop.contains("plasma") {
        Desktop::Kde
    } else if desktop.contains("xfce") {
        Desktop::Xfce
    } else if desktop.contains("mate") {
        Desktop::Mate
    } else if desktop.contains("hyprland") {
        Desktop::Hyprland
    } else if desktop.contains("sway") {
        Desktop::Sway
    } else {
        Desktop::Unknown
    }
}

pub fn command_exists(program: &str) -> bool {
    let path = Path::new(program);

    if path.is_absolute() {
        return path.is_file();
    }

    let Some(paths) = std::env::var_os("PATH") else {
        return false;
    };

    std::env::split_paths(&paths).any(|directory| directory.join(program).is_file())
}

pub fn first_available(programs: &[&str]) -> Option<String> {
    programs
        .iter()
        .find(|program| command_exists(program))
        .map(|program| program.to_string())
}

pub fn run_checked(program: &str, args: &[&str]) -> Result<(), String> {
    let output = Command::new(program)
        .args(args)
        .output()
        .map_err(|error| format!("{program}: {error}"))?;

    if output.status.success() {
        return Ok(());
    }

    let message = String::from_utf8_lossy(&output.stderr).trim().to_string();

    if message.is_empty() {
        Err(format!("{program} failed: {}", output.status,))
    } else {
        Err(message)
    }
}
