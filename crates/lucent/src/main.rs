#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod daemon;
mod window;

fn main() {
    let command = std::env::args().nth(1).unwrap_or_else(|| "toggle".into());

    let result = match command.as_str() {
        "daemon" => daemon::run(),

        "toggle" => daemon::send_command(b'T'),

        "stop" => daemon::send_command(b'S'),

        "status" => daemon::send_command(b'P'),

        "--window" => window::run(),

        "preview" => lucent_ui::run(),

        _ => Err(format!("Unknown command: {command}")),
    };

    if let Err(error) = result {
        eprintln!("Lucent: {error}");
        std::process::exit(1);
    }
}
