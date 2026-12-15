use crate::{
    SearchCategory,
    quick::{QuickKind, QuickResult},
    search::SearchItem,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ControlAction {
    Volume(u8),
    VolumeIncrease(u8),
    VolumeDecrease(u8),
    Mute,
    Unmute,
    ToggleMute,

    Brightness(u8),
    BrightnessIncrease(u8),
    BrightnessDecrease(u8),

    Wifi(bool),
    Bluetooth(bool),

    Performance,
    Balanced,
    PowerSaver,
}

fn percentage(input: &str) -> Option<u8> {
    let value = input
        .trim()
        .trim_end_matches('%')
        .trim()
        .parse::<u8>()
        .ok()?;

    (value <= 100).then_some(value)
}

fn enabled(input: &str) -> Option<bool> {
    match input.trim() {
        "on" | "enable" | "enabled" => Some(true),
        "off" | "disable" | "disabled" => Some(false),
        _ => None,
    }
}

pub fn parse(query: &str) -> Option<ControlAction> {
    use ControlAction::*;

    let query = query.trim().to_lowercase();

    match query.as_str() {
        "mute" | "mute audio" => return Some(Mute),

        "unmute" | "unmute audio" => return Some(Unmute),

        "toggle mute" => return Some(ToggleMute),

        "volume up" => return Some(VolumeIncrease(10)),

        "volume down" => return Some(VolumeDecrease(10)),

        "brightness up" => return Some(BrightnessIncrease(10)),

        "brightness down" => return Some(BrightnessDecrease(10)),

        "performance mode" | "high performance" => return Some(Performance),

        "balanced mode" | "balanced power" => return Some(Balanced),

        "battery saver" | "power saver" | "power saving" => return Some(PowerSaver),

        _ => {}
    }

    if let Some(value) = query.strip_prefix("volume ") {
        let value = value.trim();

        if let Some(value) = value.strip_prefix('+') {
            return Some(VolumeIncrease(percentage(value)?));
        }

        if let Some(value) = value.strip_prefix('-') {
            return Some(VolumeDecrease(percentage(value)?));
        }

        return Some(Volume(percentage(value)?));
    }

    if let Some(value) = query.strip_prefix("brightness ") {
        let value = value.trim();

        if let Some(value) = value.strip_prefix('+') {
            return Some(BrightnessIncrease(percentage(value)?));
        }

        if let Some(value) = value.strip_prefix('-') {
            return Some(BrightnessDecrease(percentage(value)?));
        }

        return Some(Brightness(percentage(value)?));
    }

    if let Some(value) = query
        .strip_prefix("wifi ")
        .or_else(|| query.strip_prefix("wi-fi "))
    {
        return Some(Wifi(enabled(value)?));
    }

    if let Some(value) = query.strip_prefix("bluetooth ") {
        return Some(Bluetooth(enabled(value)?));
    }

    None
}

pub fn result(query: &str) -> Option<QuickResult> {
    use ControlAction::*;

    let action = parse(query)?;

    let (title, detail, symbol, confirmation) = match &action {
        Volume(value) => (
            format!("Set Volume to {value}%"),
            format!("Change the default audio output volume to {value}%."),
            "VOL",
            false,
        ),

        VolumeIncrease(value) => (
            format!("Increase Volume by {value}%"),
            "Increase the default audio output volume.".into(),
            "VOL",
            false,
        ),

        VolumeDecrease(value) => (
            format!("Decrease Volume by {value}%"),
            "Decrease the default audio output volume.".into(),
            "VOL",
            false,
        ),

        Mute => (
            "Mute Audio".into(),
            "Mute the default audio output.".into(),
            "MUTE",
            false,
        ),

        Unmute => (
            "Unmute Audio".into(),
            "Unmute the default audio output.".into(),
            "VOL",
            false,
        ),

        ToggleMute => (
            "Toggle Audio Mute".into(),
            "Toggle the current mute state.".into(),
            "VOL",
            false,
        ),

        Brightness(value) => (
            format!("Set Brightness to {value}%"),
            format!("Set the laptop display brightness to {value}%."),
            "SUN",
            false,
        ),

        BrightnessIncrease(value) => (
            format!("Increase Brightness by {value}%"),
            "Increase the laptop display brightness.".into(),
            "SUN",
            false,
        ),

        BrightnessDecrease(value) => (
            format!("Decrease Brightness by {value}%"),
            "Decrease the laptop display brightness.".into(),
            "SUN",
            false,
        ),

        Wifi(value) => (
            if *value {
                "Enable Wi-Fi".into()
            } else {
                "Disable Wi-Fi".into()
            },
            if *value {
                "Turn on wireless networking.".into()
            } else {
                "Turn off Wi-Fi and disconnect wireless networks.".into()
            },
            "WiFi",
            !*value,
        ),

        Bluetooth(value) => (
            if *value {
                "Enable Bluetooth".into()
            } else {
                "Disable Bluetooth".into()
            },
            if *value {
                "Turn on Bluetooth.".into()
            } else {
                "Turn off Bluetooth and disconnect Bluetooth devices.".into()
            },
            "BT",
            !*value,
        ),

        Performance => (
            "Performance Mode".into(),
            "Request the system performance power profile.".into(),
            "PWR",
            false,
        ),

        Balanced => (
            "Balanced Mode".into(),
            "Use the balanced power profile.".into(),
            "PWR",
            false,
        ),

        PowerSaver => (
            "Power Saver".into(),
            "Use the power-saving profile to reduce energy consumption.".into(),
            "PWR",
            false,
        ),
    };

    Some(QuickResult {
        item: SearchItem {
            id: format!("control:{action:?}"),
            title,
            description: "System Control".into(),
            keywords: String::new(),
            category: SearchCategory::Actions,
        },

        kind: QuickKind::Control(action),

        detail,

        button: if confirmation {
            "Continue".into()
        } else {
            "Apply".into()
        },

        confirmation,

        symbol: symbol.into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume() {
        assert_eq!(parse("volume 50%"), Some(ControlAction::Volume(50)),);
    }

    #[test]
    fn relative_volume() {
        assert_eq!(parse("volume +10"), Some(ControlAction::VolumeIncrease(10)),);
    }

    #[test]
    fn invalid_percentage() {
        assert!(parse("volume 150").is_none());
        assert!(parse("brightness 101").is_none());
    }

    #[test]
    fn wifi() {
        assert_eq!(parse("wifi off"), Some(ControlAction::Wifi(false)),);
    }

    #[test]
    fn settings_not_intercepted() {
        assert!(parse("wifi settings").is_none());
    }
}
