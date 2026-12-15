use lucent_core::quick::{QuickKind, SystemAction};

use std::process::Command;

fn spawn(command: Command) -> Result<(), String> {
    crate::detached::spawn(command)
}

fn run(program: &str, arguments: &[&str]) -> Result<(), String> {
    let mut command = Command::new(program);

    command.args(arguments);

    spawn(command)
}

#[cfg(target_os = "linux")]
fn lock_screen() -> Result<(), String> {
    let desktop = std::env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .to_lowercase();

    if desktop.contains("gnome") {
        return run(
            "gdbus",
            &[
                "call",
                "--session",
                "--dest",
                "org.gnome.ScreenSaver",
                "--object-path",
                "/org/gnome/ScreenSaver",
                "--method",
                "org.gnome.ScreenSaver.Lock",
            ],
        );
    }

    if let Ok(session) = std::env::var("XDG_SESSION_ID") {
        return run("loginctl", &["lock-session", &session]);
    }

    run(
        "gdbus",
        &[
            "call",
            "--session",
            "--dest",
            "org.freedesktop.ScreenSaver",
            "--object-path",
            "/ScreenSaver",
            "--method",
            "org.freedesktop.ScreenSaver.Lock",
        ],
    )
}

#[cfg(target_os = "linux")]
fn open_settings(action: SystemAction) -> Result<(), String> {
    use crate::desktop::{self, Desktop};

    match desktop::current() {
        Desktop::Gnome => {
            let panel = match action {
                SystemAction::Wifi => "wifi",
                SystemAction::Bluetooth => "bluetooth",
                SystemAction::Display => "display",
                SystemAction::Sound => "sound",
                SystemAction::Power => "power",
                _ => "",
            };

            if panel.is_empty() {
                crate::detached::run("gnome-control-center", std::iter::empty::<&str>())
            } else {
                crate::detached::run("gnome-control-center", [panel])
            }
        }

        Desktop::Kde => {
            let panel = match action {
                SystemAction::Wifi => "kcm_networkmanagement",
                SystemAction::Bluetooth => "kcm_bluetooth",
                SystemAction::Display => "kcm_kscreen",
                SystemAction::Sound => "kcm_pulseaudio",
                SystemAction::Power => "kcm_powerdevilprofilesconfig",
                _ => "",
            };

            if !panel.is_empty() {
                if let Some(program) = desktop::first_available(&["kcmshell6", "kcmshell5"]) {
                    return crate::detached::run(&program, [panel]);
                }
            }

            crate::detached::run("systemsettings", std::iter::empty::<&str>())
        }

        Desktop::Cinnamon => {
            let panel = match action {
                SystemAction::Wifi => "network",
                SystemAction::Bluetooth => "bluetooth",
                SystemAction::Display => "display",
                SystemAction::Sound => "sound",
                SystemAction::Power => "power",
                _ => "",
            };

            if panel.is_empty() {
                crate::detached::run("cinnamon-settings", std::iter::empty::<&str>())
            } else {
                crate::detached::run("cinnamon-settings", [panel])
            }
        }

        Desktop::Xfce => {
            let program = match action {
                SystemAction::Display => "xfce4-display-settings",
                SystemAction::Sound => "pavucontrol",
                SystemAction::Power => "xfce4-power-manager-settings",
                SystemAction::Bluetooth => "blueman-manager",
                SystemAction::Wifi => "nm-connection-editor",
                _ => "xfce4-settings-manager",
            };

            crate::detached::run(program, std::iter::empty::<&str>())
        }

        Desktop::Mate => {
            let program = match action {
                SystemAction::Display => "mate-display-properties",
                SystemAction::Sound => "mate-volume-control",
                SystemAction::Power => "mate-power-preferences",
                SystemAction::Bluetooth => "blueman-manager",
                SystemAction::Wifi => "nm-connection-editor",
                _ => "mate-control-center",
            };

            crate::detached::run(program, std::iter::empty::<&str>())
        }

        _ => {
            let programs: &[&str] = match action {
                SystemAction::Wifi => &["nm-connection-editor"],
                SystemAction::Bluetooth => &["blueman-manager"],
                SystemAction::Sound => &["pavucontrol"],
                SystemAction::Display => &["wdisplays", "arandr"],
                _ => &[
                    "gnome-control-center",
                    "systemsettings",
                    "xfce4-settings-manager",
                ],
            };

            let program = desktop::first_available(programs)
                .ok_or("No supported settings application installed")?;

            crate::detached::run(&program, std::iter::empty::<&str>())
        }
    }
}

#[cfg(target_os = "linux")]
fn open_terminal(input: Option<&str>) -> Result<(), String> {
    let terminals = [
        ("ptyxis", &["--new-window", "--"][..]),
        ("gnome-terminal", &["--"][..]),
        ("kgx", &["--"][..]),
        ("konsole", &["-e"][..]),
        ("xfce4-terminal", &["-x"][..]),
        ("mate-terminal", &["-x"][..]),
        ("kitty", &["--"][..]),
        ("alacritty", &["-e"][..]),
        ("foot", &["--"][..]),
        ("wezterm", &["start", "--"][..]),
        ("xterm", &["-e"][..]),
    ];

    let mut last_error = "No supported terminal is installed".to_string();

    for (program, arguments) in terminals {
        if !crate::desktop::command_exists(program) {
            continue;
        }
        let mut command = Command::new(program);

        if let Some(home) = std::env::var_os("HOME") {
            command.current_dir(home);
        }

        if let Some(input) = input {
            command.args(arguments);

            command.args([
                "sh",
                "-c",
                r#"sh -c "$1"; result=$?; printf '\n[Exit status: %s]\n' "$result"; exec "${SHELL:-/bin/sh}""#,
                "lucent",
                input,
            ]);
        } else if program == "ptyxis" {
            command.arg("--new-window");
        }

        match spawn(command) {
            Ok(()) => return Ok(()),
            Err(error) => last_error = error,
        }
    }

    Err(last_error)
}

#[cfg(target_os = "linux")]
fn open_website(address: &str) -> Result<(), String> {
    crate::detached::run("gio", &["open", address])
}
#[cfg(target_os = "linux")]
fn logout_desktop() -> Result<(), String> {
    use crate::desktop::{self, Desktop};

    match desktop::current() {
        Desktop::Gnome => crate::detached::run("gnome-session-quit", ["--logout", "--no-prompt"]),

        Desktop::Kde => crate::detached::run(
            "busctl",
            [
                "--user",
                "call",
                "org.kde.Shutdown",
                "/Shutdown",
                "org.kde.Shutdown",
                "logout",
            ],
        ),

        Desktop::Cinnamon => {
            crate::detached::run("cinnamon-session-quit", ["--logout", "--no-prompt"])
        }

        Desktop::Xfce => crate::detached::run("xfce4-session-logout", ["--logout", "--fast"]),

        Desktop::Mate => crate::detached::run("mate-session-save", ["--logout", "--no-prompt"]),

        Desktop::Hyprland => crate::detached::run("hyprctl", ["dispatch", "exit"]),

        Desktop::Sway => crate::detached::run("swaymsg", ["exit"]),

        _ => Err("Logout is not supported on this desktop yet".into()),
    }
}
fn open_lucent_settings() -> Result<(), String> {
    let executable = std::env::current_exe().map_err(|error| error.to_string())?;

    let directory = executable
        .parent()
        .ok_or("Executable directory unavailable")?;

    let name = if cfg!(target_os = "windows") {
        "lucent-settings.exe"
    } else {
        "lucent-settings"
    };

    let path = directory.join(name);

    if !path.is_file() {
        return Err("Lucent Settings is not installed".into());
    }

    crate::detached::spawn(Command::new(path))
}

#[cfg(target_os = "linux")]
fn system_action(action: SystemAction) -> Result<(), String> {
    match action {
        SystemAction::LucentSettings => open_lucent_settings(),
        SystemAction::Lock => lock_screen(),

        SystemAction::Sleep => run("systemctl", &["suspend"]),

        SystemAction::Restart => run("systemctl", &["reboot"]),

        SystemAction::Shutdown => run("systemctl", &["poweroff"]),

        SystemAction::Logout => logout_desktop(),

        SystemAction::Terminal => open_terminal(None),

        _ => open_settings(action),
    }
}

#[cfg(target_os = "windows")]
mod windows {
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ShellExecuteW(
            hwnd: isize,
            operation: *const u16,
            file: *const u16,
            parameters: *const u16,
            directory: *const u16,
            show_command: i32,
        ) -> isize;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn LockWorkStation() -> i32;
    }

    #[link(name = "PowrProf")]
    unsafe extern "system" {
        fn SetSuspendState(hibernate: u8, force: u8, disable_wake: u8) -> u8;
    }

    fn wide(value: &str) -> Vec<u16> {
        value.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn open(address: &str) -> Result<(), String> {
        let operation = wide("open");
        let address = wide(address);

        let result = unsafe {
            ShellExecuteW(
                0,
                operation.as_ptr(),
                address.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                1,
            )
        };

        if result > 32 {
            Ok(())
        } else {
            Err(format!("Windows launch error: {result}",))
        }
    }

    pub fn lock() -> Result<(), String> {
        if unsafe { LockWorkStation() } != 0 {
            Ok(())
        } else {
            Err("Could not lock the workstation".into())
        }
    }

    pub fn sleep() -> Result<(), String> {
        if unsafe { SetSuspendState(0, 0, 0) } != 0 {
            Ok(())
        } else {
            Err("Windows denied the sleep request".into())
        }
    }
}

#[cfg(target_os = "windows")]
fn open_terminal(input: Option<&str>) -> Result<(), String> {
    use std::os::windows::process::CommandExt;

    let mut command = Command::new("cmd.exe");

    command.creation_flags(0x00000010);

    command.arg("/D");

    if let Some(home) = std::env::var_os("USERPROFILE") {
        command.current_dir(home);
    }

    if let Some(input) = input {
        command.arg("/K");
        command.raw_arg(input);
    }

    let mut child = command.spawn().map_err(|error| error.to_string())?;

    std::thread::spawn(move || {
        let _ = child.wait();
    });

    Ok(())
}

#[cfg(target_os = "windows")]
fn open_website(address: &str) -> Result<(), String> {
    windows::open(address)
}

#[cfg(target_os = "windows")]
fn system_action(action: SystemAction) -> Result<(), String> {
    match action {
        SystemAction::LucentSettings => open_lucent_settings(),
        SystemAction::Lock => windows::lock(),

        SystemAction::Sleep => windows::sleep(),

        SystemAction::Restart => run("shutdown.exe", &["/r", "/t", "0"]),

        SystemAction::Shutdown => run("shutdown.exe", &["/s", "/t", "0"]),

        SystemAction::Terminal => open_terminal(None),

        SystemAction::Logout => run("shutdown.exe", &["/l"]),

        SystemAction::Settings => windows::open("ms-settings:"),

        SystemAction::Wifi => windows::open("ms-settings:network-wifi"),

        SystemAction::Bluetooth => windows::open("ms-settings:bluetooth"),

        SystemAction::Display => windows::open("ms-settings:display"),

        SystemAction::Sound => windows::open("ms-settings:sound"),

        SystemAction::Power => windows::open("ms-settings:powersleep"),
    }
}

pub fn execute(kind: &QuickKind, confirmed: bool) -> Result<(), String> {
    if matches!(
        kind,
        QuickKind::Command(_)
            | QuickKind::System(
                SystemAction::Restart
                    | SystemAction::Shutdown
                    | SystemAction::Sleep
                    | SystemAction::Logout
            )
    ) && !confirmed
    {
        return Err("Explicit confirmation required".into());
    }

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    {
        match kind {
            QuickKind::Workflow(workflow) => crate::workflows::execute(workflow, confirmed),
            QuickKind::Control(action) => {
                if matches!(
                    action,
                    lucent_core::controls::ControlAction::Wifi(false)
                        | lucent_core::controls::ControlAction::Bluetooth(false)
                ) && !confirmed
                {
                    return Err("Explicit confirmation required".into());
                }

                crate::controls::execute(action)
            }
            QuickKind::Copy(_) => Err("Clipboard action must be handled by the UI".into()),

            QuickKind::System(action) => system_action(*action),

            QuickKind::Website(address) => {
                if !address.starts_with("https://") && !address.starts_with("http://") {
                    return Err("Unsupported URL scheme".into());
                }

                open_website(address)
            }

            QuickKind::Command(command) => open_terminal(Some(command)),
        }
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = kind;

        Err("Unsupported platform".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn destructive_actions_require_confirmation() {
        let result = execute(&QuickKind::System(SystemAction::Shutdown), false);

        assert!(result.is_err());
    }

    #[test]
    fn commands_require_confirmation() {
        let result = execute(&QuickKind::Command("echo hello".into()), false);

        assert!(result.is_err());
    }
}
