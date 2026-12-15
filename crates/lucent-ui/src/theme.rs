use eframe::egui::Color32;

use std::process::Command;

#[cfg(target_os = "linux")]
use std::{
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
    path::PathBuf,
    time::UNIX_EPOCH,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    Auto,
    Light,
    Dark,
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub surface: [u8; 3],
    pub primary: Color32,
    pub secondary: Color32,
    pub border: Color32,
    pub dark: bool,
}

impl Palette {
    pub fn new(dark: bool, accent: Option<[u8; 3]>) -> Self {
        let mut surface = if dark { [38, 40, 45] } else { [231, 234, 239] };

        if let Some(accent) = accent {
            let strength = if dark { 0.12 } else { 0.17 };

            for i in 0..3 {
                surface[i] = (surface[i] as f32 * (1.0 - strength) + accent[i] as f32 * strength)
                    .round() as u8;
            }
        }

        Self {
            surface,

            primary: if dark {
                Color32::from_rgb(245, 246, 249)
            } else {
                Color32::from_rgb(32, 37, 43)
            },

            secondary: if dark {
                Color32::from_rgb(190, 194, 202)
            } else {
                Color32::from_rgb(67, 75, 85)
            },

            border: Color32::from_white_alpha(if dark { 45 } else { 115 }),

            dark,
        }
    }

    pub fn fill(&self, alpha: u8) -> Color32 {
        Color32::from_rgba_unmultiplied(self.surface[0], self.surface[1], self.surface[2], alpha)
    }
}

pub fn theme_mode() -> ThemeMode {
    match lucent_core::preferences::appearance_value("LUCENT_THEME")
        .unwrap_or_default()
        .trim()
        .to_lowercase()
        .as_str()
    {
        "light" => ThemeMode::Light,
        "dark" => ThemeMode::Dark,
        _ => ThemeMode::Auto,
    }
}

#[cfg(target_os = "linux")]
fn read_setting(schema: &str, key: &str) -> Option<String> {
    let output = Command::new("gsettings")
        .args(["get", schema, key])
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    Some(
        String::from_utf8_lossy(&output.stdout)
            .trim()
            .trim_matches('\'')
            .to_string(),
    )
}

pub fn system_dark() -> bool {
    #[cfg(target_os = "linux")]
    {
        if let Some(scheme) = read_setting("org.gnome.desktop.interface", "color-scheme") {
            return scheme == "prefer-dark";
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Ok(output) = Command::new("reg")
            .args([
                "query",
                "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize",
                "/v",
                "AppsUseLightTheme",
            ])
            .output()
        {
            let text = String::from_utf8_lossy(&output.stdout);

            return text
                .lines()
                .find(|line| line.contains("AppsUseLightTheme"))
                .and_then(|line| line.split_whitespace().last())
                == Some("0x0");
        }
    }

    false
}

#[cfg(target_os = "linux")]
fn decode_file_uri(uri: &str) -> Option<String> {
    let source = uri.strip_prefix("file://")?;

    let bytes = source.as_bytes();

    let mut result = Vec::with_capacity(bytes.len());

    let mut index = 0;

    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).ok()?;

            result.push(u8::from_str_radix(hex, 16).ok()?);

            index += 3;
        } else {
            result.push(bytes[index]);
            index += 1;
        }
    }

    String::from_utf8(result).ok()
}

#[cfg(target_os = "linux")]
fn cache_path(dark: bool) -> Option<PathBuf> {
    let directory = if let Some(cache) = std::env::var_os("XDG_CACHE_HOME") {
        PathBuf::from(cache)
    } else {
        PathBuf::from(std::env::var_os("HOME")?).join(".cache")
    };

    let directory = directory.join("lucent");

    std::fs::create_dir_all(&directory).ok()?;

    Some(directory.join(if dark {
        "wallpaper-dark-v1"
    } else {
        "wallpaper-light-v1"
    }))
}

#[cfg(target_os = "linux")]
fn wallpaper_key(path: &str) -> Option<u64> {
    let metadata = std::fs::metadata(path).ok()?;

    let modified = metadata
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_nanos();

    let mut hasher = DefaultHasher::new();

    path.hash(&mut hasher);
    modified.hash(&mut hasher);
    metadata.len().hash(&mut hasher);

    Some(hasher.finish())
}

#[cfg(target_os = "linux")]
fn read_cached_color(dark: bool, key: u64) -> Option<[u8; 3]> {
    let text = std::fs::read_to_string(cache_path(dark)?).ok()?;

    let mut parts = text.split_whitespace();

    let saved_key = parts.next()?.parse::<u64>().ok()?;

    if saved_key != key {
        return None;
    }

    Some([
        parts.next()?.parse::<u8>().ok()?,
        parts.next()?.parse::<u8>().ok()?,
        parts.next()?.parse::<u8>().ok()?,
    ])
}

#[cfg(target_os = "linux")]
fn save_cached_color(dark: bool, key: u64, color: [u8; 3]) {
    if let Some(path) = cache_path(dark) {
        let data = format!("{} {} {} {}", key, color[0], color[1], color[2],);

        let _ = std::fs::write(path, data);
    }
}

#[cfg(target_os = "linux")]
fn extract_wallpaper_color(path: &str) -> Option<[u8; 3]> {
    let output = Command::new("magick")
        .args([
            path,
            "-thumbnail",
            "24x24!",
            "-colorspace",
            "sRGB",
            "-alpha",
            "off",
            "-depth",
            "8",
            "rgb:-",
        ])
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    let mut sum = [0.0_f32; 3];
    let mut total = 0.0_f32;

    for pixel in output.stdout.chunks_exact(3) {
        let min = *pixel.iter().min()? as f32;
        let max = *pixel.iter().max()? as f32;

        let saturation = (max - min) / 255.0;

        let weight = 0.25 + saturation;

        for i in 0..3 {
            sum[i] += pixel[i] as f32 * weight;
        }

        total += weight;
    }

    if total <= 0.0 {
        return None;
    }

    Some([
        (sum[0] / total) as u8,
        (sum[1] / total) as u8,
        (sum[2] / total) as u8,
    ])
}

pub fn wallpaper_color(dark: bool) -> Option<[u8; 3]> {
    #[cfg(target_os = "linux")]
    {
        let key_name = if dark {
            "picture-uri-dark"
        } else {
            "picture-uri"
        };

        let uri = read_setting("org.gnome.desktop.background", key_name)?;

        let path = decode_file_uri(&uri)?;

        let key = wallpaper_key(&path)?;

        if let Some(color) = read_cached_color(dark, key) {
            return Some(color);
        }

        let color = extract_wallpaper_color(&path)?;

        save_cached_color(dark, key, color);

        return Some(color);
    }

    #[cfg(not(target_os = "linux"))]
    {
        let _ = dark;
        None
    }
}

pub fn load_palette() -> Palette {
    let dark = match theme_mode() {
        ThemeMode::Auto => system_dark(),
        ThemeMode::Light => false,
        ThemeMode::Dark => true,
    };

    let accent = if lucent_core::preferences::appearance_value("LUCENT_WALLPAPER_TINT").as_deref()
        == Ok("0")
    {
        None
    } else {
        wallpaper_color(dark)
    };

    Palette::new(dark, accent)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neutral_light_palette() {
        let palette = Palette::new(false, None);

        assert!(!palette.dark);

        assert_eq!(palette.surface, [231, 234, 239],);
    }

    #[test]
    fn neutral_dark_palette() {
        let palette = Palette::new(true, None);

        assert!(palette.dark);

        assert_eq!(palette.surface, [38, 40, 45],);
    }

    #[test]
    fn wallpaper_tint_is_applied() {
        let neutral = Palette::new(false, None);

        let tinted = Palette::new(false, Some([20, 80, 200]));

        assert_ne!(neutral.surface, tinted.surface,);
    }

    #[test]
    fn opacity_is_preserved() {
        let palette = Palette::new(false, None);

        assert_eq!(palette.fill(155).a(), 155,);
    }
}
