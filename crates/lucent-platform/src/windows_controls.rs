use lucent_core::controls::ControlAction;

use std::{os::windows::process::CommandExt, process::Command};

use windows::Win32::{
    Media::Audio::{
        Endpoints::IAudioEndpointVolume, IMMDeviceEnumerator, MMDeviceEnumerator, eMultimedia,
        eRender,
    },
    System::Com::{
        CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
    },
};

fn run(program: &str, args: &[&str]) -> Result<(), String> {
    let output = Command::new(program)
        .args(args)
        .creation_flags(0x08000000)
        .output()
        .map_err(|error| error.to_string())?;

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

struct ComGuard;

impl Drop for ComGuard {
    fn drop(&mut self) {
        unsafe {
            CoUninitialize();
        }
    }
}

fn audio(action: ControlAction) -> Result<(), String> {
    std::thread::spawn(move || unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED)
            .ok()
            .map_err(|error| error.to_string())?;

        let _guard = ComGuard;

        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                .map_err(|error| error.to_string())?;

        let device = enumerator
            .GetDefaultAudioEndpoint(eRender, eMultimedia)
            .map_err(|error| error.to_string())?;

        let endpoint: IAudioEndpointVolume = device
            .Activate(CLSCTX_ALL, None)
            .map_err(|error| error.to_string())?;

        let context = std::ptr::null();

        use ControlAction::*;

        match action {
            Volume(value) => endpoint.SetMasterVolumeLevelScalar(value as f32 / 100.0, context),

            VolumeIncrease(value) => {
                let current = endpoint
                    .GetMasterVolumeLevelScalar()
                    .map_err(|error| error.to_string())?;

                endpoint.SetMasterVolumeLevelScalar(
                    (current + value as f32 / 100.0).clamp(0.0, 1.0),
                    context,
                )
            }

            VolumeDecrease(value) => {
                let current = endpoint
                    .GetMasterVolumeLevelScalar()
                    .map_err(|error| error.to_string())?;

                endpoint.SetMasterVolumeLevelScalar(
                    (current - value as f32 / 100.0).clamp(0.0, 1.0),
                    context,
                )
            }

            Mute => endpoint.SetMute(true.into(), context),

            Unmute => endpoint.SetMute(false.into(), context),

            ToggleMute => {
                let muted = endpoint.GetMute().map_err(|error| error.to_string())?;

                endpoint.SetMute((!muted.as_bool()).into(), context)
            }

            _ => {
                return Err("Unsupported audio operation".into());
            }
        }
        .map_err(|error| error.to_string())
    })
    .join()
    .map_err(|_| "Windows audio worker failed".to_string())?
}

fn brightness(action: &ControlAction) -> Result<(), String> {
    use ControlAction::*;

    let expression = match action {
        Brightness(value) => {
            format!("{}", (*value).max(1))
        }

        BrightnessIncrease(value) => {
            format!("$current + {value}")
        }

        BrightnessDecrease(value) => {
            format!("$current - {value}")
        }

        _ => return Err("Unsupported brightness operation".into()),
    };

    let script = format!(
        r#"
        $ErrorActionPreference = 'Stop'

        $monitor = Get-CimInstance `
            -Namespace root/WMI `
            -ClassName WmiMonitorBrightness |
            Where-Object {{ $_.Active }} |
            Select-Object -First 1

        if (-not $monitor) {{
            throw 'No supported internal display found'
        }}

        $current = [int]$monitor.CurrentBrightness

        $value = [Math]::Max(
            1,
            [Math]::Min(100, ({expression}))
        )

        $methods = Get-CimInstance `
            -Namespace root/WMI `
            -ClassName WmiMonitorBrightnessMethods |
            Where-Object {{
                $_.InstanceName -eq $monitor.InstanceName
            }} |
            Select-Object -First 1

        if (-not $methods) {{
            throw 'Brightness controls unavailable'
        }}

        $result = Invoke-CimMethod `
            -InputObject $methods `
            -MethodName WmiSetBrightness `
            -Arguments @{{
                Timeout = [uint32]0
                Brightness = [byte]$value
            }}

        if ($result.ReturnValue -ne 0) {{
            throw 'Brightness change failed'
        }}
        "#,
    );

    run(
        "powershell.exe",
        &["-NoProfile", "-NonInteractive", "-Command", &script],
    )
}

pub fn execute(action: &ControlAction) -> Result<(), String> {
    use ControlAction::*;

    match action {
        Volume(_) | VolumeIncrease(_) | VolumeDecrease(_) | Mute | Unmute | ToggleMute => {
            audio(action.clone())
        }

        Brightness(_) | BrightnessIncrease(_) | BrightnessDecrease(_) => brightness(action),

        Performance => run("powercfg.exe", &["/setactive", "SCHEME_MIN"]),

        Balanced => run("powercfg.exe", &["/setactive", "SCHEME_BALANCED"]),

        PowerSaver => run("powercfg.exe", &["/setactive", "SCHEME_MAX"]),

        Wifi(_) | Bluetooth(_) => Err(
            "Windows radio control is not available yet. Use network or Bluetooth settings.".into(),
        ),
    }
}
