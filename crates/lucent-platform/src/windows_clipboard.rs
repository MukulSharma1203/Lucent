use arboard::{Clipboard, ImageData};

use image::{ExtendedColorType, ImageEncoder, codecs::png::PngEncoder};

use sha2::{Digest, Sha256};

use std::{borrow::Cow, fs, path::Path, time::Duration};

const MAX_TEXT: usize = 128 * 1024;
const MAX_IMAGE: usize = 8 * 1024 * 1024;
const MAX_PIXELS: usize = 16 * 1024 * 1024;

#[link(name = "user32")]
unsafe extern "system" {
    fn GetClipboardSequenceNumber() -> u32;

    fn RegisterClipboardFormatW(name: *const u16) -> u32;

    fn IsClipboardFormatAvailable(format: u32) -> i32;
}

fn sequence() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}

fn protected_content() -> bool {
    for name in [
        "ExcludeClipboardContentFromMonitorProcessing",
        "CanIncludeInClipboardHistory",
        "CanUploadToCloudClipboard",
        "Clipboard Viewer Ignore",
    ] {
        let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();

        let format = unsafe { RegisterClipboardFormatW(wide.as_ptr()) };

        if format != 0 && unsafe { IsClipboardFormatAvailable(format) } != 0 {
            return true;
        }
    }

    false
}

fn save(bytes: &[u8], extension: &str) -> Result<(), String> {
    let root = crate::clipboard::root().ok_or("Clipboard storage unavailable")?;

    let directory = root.join("entries");

    fs::create_dir_all(&directory).map_err(|error| error.to_string())?;

    let hash = Sha256::digest(bytes);

    let path = directory.join(format!("{hash:x}.{extension}"));

    let temporary = directory.join(format!(".capture-{}.tmp", std::process::id(),));

    fs::write(&temporary, bytes).map_err(|error| error.to_string())?;

    fs::rename(&temporary, &path).map_err(|error| {
        let _ = fs::remove_file(&temporary);

        error.to_string()
    })?;

    crate::clipboard::prune();

    Ok(())
}

fn capture(expected_sequence: u32) {
    if protected_content() {
        return;
    }

    let Ok(mut clipboard) = Clipboard::new() else {
        return;
    };

    if let Ok(image) = clipboard.get_image() {
        let Some(pixels) = image.width.checked_mul(image.height) else {
            return;
        };

        if pixels == 0 || pixels > MAX_PIXELS {
            return;
        }

        let mut encoded = Vec::new();

        let result = PngEncoder::new(&mut encoded).write_image(
            &image.bytes,
            image.width as u32,
            image.height as u32,
            ExtendedColorType::Rgba8,
        );

        if result.is_ok()
            && encoded.len() <= MAX_IMAGE
            && sequence() == expected_sequence
            && !protected_content()
        {
            let _ = save(&encoded, "png");
        }

        return;
    }

    if let Ok(text) = clipboard.get_text() {
        if !text.trim().is_empty()
            && text.len() <= MAX_TEXT
            && !text.contains('\0')
            && sequence() == expected_sequence
            && !protected_content()
        {
            let _ = save(text.as_bytes(), "txt");
        }
    }
}

pub fn enabled() -> bool {
    crate::clipboard::root()
        .map(|root| root.join("capture-enabled").is_file())
        .unwrap_or(false)
}

pub fn set_enabled(value: bool) -> Result<(), String> {
    let root = crate::clipboard::root().ok_or("Clipboard storage unavailable")?;

    fs::create_dir_all(&root).map_err(|error| error.to_string())?;

    let marker = root.join("capture-enabled");

    if value {
        fs::write(marker, []).map_err(|error| error.to_string())
    } else {
        match fs::remove_file(marker) {
            Ok(()) => Ok(()),

            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),

            Err(error) => Err(error.to_string()),
        }
    }
}

pub fn monitor() {
    let mut previous = sequence();

    loop {
        std::thread::sleep(Duration::from_millis(500));

        let current = sequence();

        if current == previous {
            continue;
        }

        previous = current;

        if enabled() {
            capture(current);
        }
    }
}

pub fn restore_path(path: &Path) -> Result<(), String> {
    let mut clipboard = Clipboard::new().map_err(|error| error.to_string())?;

    if path.extension().and_then(|s| s.to_str()) == Some("txt") {
        let text = fs::read_to_string(path).map_err(|error| error.to_string())?;

        if text.len() > MAX_TEXT {
            return Err("Clipboard text is too large".into());
        }

        return clipboard.set_text(text).map_err(|error| error.to_string());
    }

    let mut reader = image::ImageReader::open(path).map_err(|error| error.to_string())?;

    let mut limits = image::Limits::default();

    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(128 * 1024 * 1024);

    reader.limits(limits);

    let image = reader
        .decode()
        .map_err(|error| error.to_string())?
        .to_rgba8();

    let width = image.width() as usize;
    let height = image.height() as usize;

    if width.saturating_mul(height) > MAX_PIXELS {
        return Err("Clipboard image is too large".into());
    }

    clipboard
        .set_image(ImageData {
            width,
            height,
            bytes: Cow::Owned(image.into_raw()),
        })
        .map_err(|error| error.to_string())
}
