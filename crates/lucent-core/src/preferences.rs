use serde::{Deserialize, Serialize};

use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

static TEMP_ID: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub theme: String,
    pub blur: bool,
    pub wallpaper_tint: bool,

    pub search_delay: u64,

    pub search_applications: bool,
    pub search_actions: bool,
    pub search_workflows: bool,
    pub search_plugins: bool,

    pub clipboard_enabled: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            theme: "auto".into(),
            blur: true,
            wallpaper_tint: true,

            search_delay: 50,

            search_applications: true,
            search_actions: true,
            search_workflows: true,
            search_plugins: true,

            clipboard_enabled: true,
        }
    }
}

pub fn config_directory() -> Option<PathBuf> {
    crate::workflows::config_path().and_then(|path| path.parent().map(Path::to_path_buf))
}

pub fn config_path() -> Option<PathBuf> {
    Some(config_directory()?.join("preferences.json"))
}

pub fn read_json<T>(path: &Path, limit: u64) -> Result<T, String>
where
    T: serde::de::DeserializeOwned,
{
    let metadata = fs::metadata(path).map_err(|error| error.to_string())?;

    if metadata.len() > limit {
        return Err("Configuration file is too large".into());
    }

    let data = fs::read(path).map_err(|error| error.to_string())?;

    serde_json::from_slice(&data).map_err(|error| error.to_string())
}

pub fn write_json<T>(path: &Path, value: &T) -> Result<(), String>
where
    T: Serialize,
{
    let parent = path.parent().ok_or("Invalid configuration path")?;

    fs::create_dir_all(parent).map_err(|error| error.to_string())?;

    let data = serde_json::to_vec_pretty(value).map_err(|error| error.to_string())?;

    let sequence = TEMP_ID.fetch_add(1, Ordering::Relaxed);

    let temporary = parent.join(format!(".lucent-{}-{sequence}.tmp", std::process::id(),));

    fs::write(&temporary, data).map_err(|error| error.to_string())?;

    if let Err(error) = fs::rename(&temporary, path) {
        let _ = fs::remove_file(&temporary);

        return Err(error.to_string());
    }

    Ok(())
}

impl Preferences {
    pub fn load() -> Self {
        let Some(path) = config_path() else {
            return Self::default();
        };

        let mut preferences: Self = read_json(&path, 65536).unwrap_or_default();

        preferences.sanitize();

        preferences
    }

    pub fn sanitize(&mut self) {
        if !matches!(self.theme.as_str(), "auto" | "light" | "dark") {
            self.theme = "auto".into();
        }

        self.search_delay = self.search_delay.clamp(0, 250);
    }

    pub fn save(&self) -> Result<(), String> {
        let path = config_path().ok_or("Configuration directory unavailable")?;

        let mut preferences = self.clone();

        preferences.sanitize();

        write_json(&path, &preferences)
    }
}
pub fn appearance_value(key: &str) -> Result<String, std::env::VarError> {
    let preferences = Preferences::load();

    match key {
        "LUCENT_THEME" => Ok(preferences.theme),

        "LUCENT_BLUR" => Ok(if preferences.blur { "1" } else { "0" }.into()),

        "LUCENT_WALLPAPER_TINT" => Ok(if preferences.wallpaper_tint { "1" } else { "0" }.into()),

        _ => std::env::var(key),
    }
}
