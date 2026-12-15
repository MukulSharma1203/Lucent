use std::{ffi::OsStr, process::Command};

#[cfg(not(target_os = "linux"))]
use std::process::Stdio;

#[cfg(target_os = "linux")]
pub fn spawn(command: Command) -> Result<(), String> {
    let mut runner = Command::new("systemd-run");

    runner.args([
        "--user",
        "--collect",
        "--quiet",
        "--service-type=exec",
        "--property=ExitType=cgroup",
        "--slice=app.slice",
        "--expand-environment=no",
    ]);

    if let Some(directory) = command.get_current_dir() {
        let mut option = std::ffi::OsString::from("--working-directory=");

        option.push(directory.as_os_str());

        runner.arg(option);
    }

    runner.arg("--");

    runner.arg(command.get_program());

    runner.args(command.get_args());

    let output = runner.output().map_err(|error| error.to_string())?;

    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
    }
}

#[cfg(not(target_os = "linux"))]
pub fn spawn(mut command: Command) -> Result<(), String> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| error.to_string())?;

    std::thread::spawn(move || {
        let _ = child.wait();
    });

    Ok(())
}

pub fn run<I, S>(program: &str, arguments: I) -> Result<(), String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let mut command = Command::new(program);

    command.args(arguments);

    spawn(command)
}
