use lucent_core::controls::ControlAction;

#[cfg(target_os = "linux")]
fn run(program: &str, args: &[&str]) -> Result<(), String> {
    let output = std::process::Command::new(program)
        .args(args)
        .env("LC_ALL", "C")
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

#[cfg(target_os = "linux")]
fn volume(value: &str) -> Result<(), String> {
    run(
        "wpctl",
        &[
            "set-volume",
            "@DEFAULT_AUDIO_SINK@",
            value,
            "--limit",
            "1.0",
        ],
    )
}

#[cfg(target_os = "linux")]
fn mute(value: &str) -> Result<(), String> {
    run("wpctl", &["set-mute", "@DEFAULT_AUDIO_SINK@", value])
}

#[cfg(target_os = "linux")]
fn brightness(value: &str) -> Result<(), String> {
    run(
        "brightnessctl",
        &["--class=backlight", "--min-value=1", "set", value],
    )
}
#[cfg(target_os = "linux")]
fn power_profile(profile: &str) -> Result<(), String> {
    run(
        "busctl",
        &[
            "--system",
            "set-property",
            "org.freedesktop.UPower.PowerProfiles",
            "/org/freedesktop/UPower/PowerProfiles",
            "org.freedesktop.UPower.PowerProfiles",
            "ActiveProfile",
            "s",
            profile,
        ],
    )
}
#[cfg(target_os = "linux")]
pub fn execute(action: &ControlAction) -> Result<(), String> {
    use ControlAction::*;

    match action {
        Volume(value) => volume(&format!("{value}%")),

        VolumeIncrease(value) => volume(&format!("{value}%+")),

        VolumeDecrease(value) => volume(&format!("{value}%-")),

        Mute => mute("1"),

        Unmute => mute("0"),

        ToggleMute => mute("toggle"),

        Brightness(value) => brightness(&format!("{}%", (*value).max(1))),

        BrightnessIncrease(value) => brightness(&format!("+{value}%")),

        BrightnessDecrease(value) => brightness(&format!("{value}%-")),

        Wifi(value) => run(
            "nmcli",
            &["radio", "wifi", if *value { "on" } else { "off" }],
        ),

        Bluetooth(value) => run(
            "bluetoothctl",
            &["power", if *value { "on" } else { "off" }],
        ),

        Performance => power_profile("performance"),

        Balanced => power_profile("balanced"),

        PowerSaver => power_profile("power-saver"),
    }
}

#[cfg(target_os = "windows")]
pub fn execute(action: &ControlAction) -> Result<(), String> {
    crate::windows_controls::execute(action)
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn execute(_: &ControlAction) -> Result<(), String> {
    Err("Unsupported platform".into())
}
