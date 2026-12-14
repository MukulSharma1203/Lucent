use interprocess::local_socket::{ListenerOptions, Name, Stream, prelude::*};

use std::{
    io::{Read, Write},
    process::{ChildStdin, Command, Stdio},
    sync::{Arc, Mutex},
    thread,
};

#[derive(Default)]
enum WindowState {
    #[default]
    Closed,
    Open(ChildStdin),
    Closing,
}

type SharedState = Arc<Mutex<WindowState>>;

#[cfg(target_os = "linux")]
fn socket_name() -> Result<Name<'static>, String> {
    use interprocess::local_socket::GenericFilePath;

    let runtime_dir = std::env::var_os("XDG_RUNTIME_DIR").ok_or("XDG_RUNTIME_DIR is not set")?;

    let directory = std::path::PathBuf::from(runtime_dir).join("lucent");

    std::fs::create_dir_all(&directory).map_err(|e| e.to_string())?;

    directory
        .join("control.sock")
        .into_os_string()
        .to_fs_name::<GenericFilePath>()
        .map_err(|e| e.to_string())
}

#[cfg(target_os = "windows")]
fn socket_name() -> Result<Name<'static>, String> {
    use interprocess::local_socket::GenericNamespaced;

    let username = std::env::var("USERNAME").unwrap_or_else(|_| "default".into());

    format!("lucent-{username}-control")
        .to_ns_name::<GenericNamespaced>()
        .map_err(|e| e.to_string())
}

fn toggle_window(shared: &SharedState) -> Result<(), String> {
    let mut state = shared.lock().map_err(|e| e.to_string())?;

    match &mut *state {
        WindowState::Open(stdin) => {
            let _ = stdin.write_all(b"C");
            let _ = stdin.flush();

            *state = WindowState::Closing;

            return Ok(());
        }

        WindowState::Closing => {
            return Ok(());
        }

        WindowState::Closed => {}
    }

    let executable = std::env::current_exe().map_err(|e| e.to_string())?;

    let mut child = Command::new(executable)
        .arg("--window")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|e| e.to_string())?;

    let stdin = child.stdin.take().ok_or("Failed to create window IPC")?;

    *state = WindowState::Open(stdin);

    let shared_clone = Arc::clone(shared);

    thread::spawn(move || {
        let _ = child.wait();

        if let Ok(mut state) = shared_clone.lock() {
            *state = WindowState::Closed;
        }
    });

    Ok(())
}

fn close_window(shared: &SharedState) {
    if let Ok(mut state) = shared.lock() {
        if let WindowState::Open(stdin) = &mut *state {
            let _ = stdin.write_all(b"C");
            let _ = stdin.flush();

            *state = WindowState::Closing;
        }
    }
}

fn get_status(shared: &SharedState) -> &'static str {
    match shared.lock() {
        Ok(state) => match &*state {
            WindowState::Closed => "Daemon active; window closed",
            WindowState::Open(_) => "Daemon active; window open",
            WindowState::Closing => "Daemon active; window closing",
        },

        Err(_) => "Daemon active; state unavailable",
    }
}

pub fn run() -> Result<(), String> {
    let name = socket_name()?;

    let listener = ListenerOptions::new()
        .name(name)
        .create_sync()
        .map_err(|error| {
            format!(
                "Cannot start daemon: {error}. \
                 Lucent may already be running."
            )
        })?;

    let shared: SharedState = Arc::new(Mutex::new(WindowState::Closed));

    println!("Lucent daemon started");

    loop {
        let mut connection = match listener.accept() {
            Ok(connection) => connection,

            Err(error) => {
                eprintln!("IPC error: {error}");
                continue;
            }
        };

        let mut command = [0_u8; 1];

        if connection.read_exact(&mut command).is_err() {
            continue;
        }

        match command[0] {
            b'T' => {
                let response = match toggle_window(&shared) {
                    Ok(()) => "OK".to_string(),

                    Err(error) => format!("ERROR: {error}"),
                };

                let _ = connection.write_all(response.as_bytes());
            }

            b'P' => {
                let _ = connection.write_all(get_status(&shared).as_bytes());
            }

            b'S' => {
                close_window(&shared);

                let _ = connection.write_all(b"Daemon stopped");

                break;
            }

            _ => {
                let _ = connection.write_all(b"ERROR: Unknown command");
            }
        }
    }

    Ok(())
}

pub fn send_command(command: u8) -> Result<(), String> {
    let name = socket_name()?;

    let mut connection =
        Stream::connect(name).map_err(|error| format!("Daemon unavailable: {error}"))?;

    connection
        .write_all(&[command])
        .map_err(|e| e.to_string())?;

    let mut response = String::new();

    connection
        .read_to_string(&mut response)
        .map_err(|e| e.to_string())?;

    if response.starts_with("ERROR:") {
        return Err(response);
    }

    if !response.is_empty() && response != "OK" {
        println!("{response}");
    }

    Ok(())
}
