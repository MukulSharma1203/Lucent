use crate::files::FileEntry;

use image::{DynamicImage, ImageReader, Limits};

use std::{
    fs::File,
    io::{Cursor, Read},
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

pub enum Preview {
    Image {
        width: usize,
        height: usize,
        rgba: Vec<u8>,
    },

    Text(String),

    Details,
}

const PREVIEW_SIZE: u32 = 640;
const MAX_TEXT_BYTES: u64 = 16384;
const MAX_OUTPUT_BYTES: u64 = 8 * 1024 * 1024;

fn limits() -> Limits {
    let mut limits = Limits::default();

    limits.max_image_width = Some(16384);
    limits.max_image_height = Some(16384);
    limits.max_alloc = Some(128 * 1024 * 1024);

    limits
}

fn make_image(image: DynamicImage) -> Preview {
    let image = image.thumbnail(PREVIEW_SIZE, PREVIEW_SIZE).to_rgba8();

    Preview::Image {
        width: image.width() as usize,
        height: image.height() as usize,
        rgba: image.into_raw(),
    }
}

fn image_from_file(path: &Path) -> Option<Preview> {
    let mut reader = ImageReader::open(path).ok()?.with_guessed_format().ok()?;

    reader.limits(limits());

    Some(make_image(reader.decode().ok()?))
}

fn image_from_bytes(bytes: Vec<u8>) -> Option<Preview> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;

    reader.limits(limits());

    Some(make_image(reader.decode().ok()?))
}

fn run_preview_command(mut command: Command) -> Option<Vec<u8>> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;

    let stdout = child.stdout.take()?;

    let reader = thread::spawn(move || {
        let mut bytes = Vec::new();

        stdout
            .take(MAX_OUTPUT_BYTES + 1)
            .read_to_end(&mut bytes)
            .ok()?;

        if bytes.len() as u64 > MAX_OUTPUT_BYTES {
            return None;
        }

        Some(bytes)
    });

    let start = Instant::now();

    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let output = reader.join().ok()??;

                return if status.success() { Some(output) } else { None };
            }

            Ok(None) => {
                if start.elapsed() > Duration::from_secs(4) {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = reader.join();

                    return None;
                }

                thread::sleep(Duration::from_millis(20));
            }

            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = reader.join();

                return None;
            }
        }
    }
}

fn pdf_preview(path: &Path) -> Option<Preview> {
    let mut command = Command::new("pdftocairo");

    command.args([
        "-png",
        "-singlefile",
        "-f",
        "1",
        "-l",
        "1",
        "-scale-to",
        "640",
    ]);

    command.arg(path);
    command.arg("-");

    image_from_bytes(run_preview_command(command)?)
}

fn video_preview(path: &Path) -> Option<Preview> {
    let mut command = Command::new("ffmpeg");

    command.args([
        "-nostdin",
        "-hide_banner",
        "-loglevel",
        "error",
        "-ss",
        "1",
        "-i",
    ]);

    command.arg(path);

    command.args([
        "-map",
        "0:v:0",
        "-frames:v",
        "1",
        "-vf",
        "scale=640:640:force_original_aspect_ratio=decrease",
        "-an",
        "-sn",
        "-c:v",
        "png",
        "-f",
        "image2pipe",
        "pipe:1",
    ]);

    image_from_bytes(run_preview_command(command)?)
}

fn text_preview(path: &Path) -> Option<Preview> {
    let file = File::open(path).ok()?;

    let mut bytes = Vec::new();

    file.take(MAX_TEXT_BYTES).read_to_end(&mut bytes).ok()?;

    if bytes.contains(&0) {
        return None;
    }

    let text = String::from_utf8_lossy(&bytes);

    let text: String = text
        .chars()
        .map(|character| {
            if character.is_control() && character != '\n' && character != '\t' && character != '\r'
            {
                ' '
            } else {
                character
            }
        })
        .collect();

    let mut result = text
        .lines()
        .take(30)
        .map(|line| line.chars().take(180).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n");

    if result.is_empty() {
        result = "Empty file".into();
    }

    Some(Preview::Text(result))
}

pub fn generate(entry: &FileEntry) -> Preview {
    if entry.directory {
        return Preview::Details;
    }

    let Ok(metadata) = std::fs::symlink_metadata(&entry.path) else {
        return Preview::Details;
    };

    if !metadata.is_file() {
        return Preview::Details;
    }

    let preview = match entry.extension.as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "ico" | "tiff" | "tif" => {
            image_from_file(&entry.path)
        }

        "pdf" => pdf_preview(&entry.path),

        "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" => video_preview(&entry.path),

        "txt" | "md" | "log" | "rs" | "py" | "cpp" | "c" | "h" | "hpp" | "java" | "js" | "ts"
        | "go" | "html" | "css" | "json" | "toml" | "yaml" | "yml" | "xml" | "csv" | "sh"
        | "fish" | "conf" | "ini" | "sql" | "lua" => text_preview(&entry.path),

        _ => None,
    };

    preview.unwrap_or(Preview::Details)
}
