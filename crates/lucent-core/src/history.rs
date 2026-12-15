use serde::{Deserialize, Serialize};

use std::{
    collections::HashMap,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct UsageEntry {
    pub count: u32,
    pub last_used: u64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct UsageHistory {
    entries: HashMap<String, UsageEntry>,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn history_path() -> Option<PathBuf> {
    #[cfg(target_os = "linux")]
    let root = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .map(|p| p.join(".local/share"))
        })?;

    #[cfg(target_os = "windows")]
    let root = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);

    Some(root.join("lucent").join("usage.json"))
}

impl UsageHistory {
    pub fn load() -> Self {
        history_path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|data| serde_json::from_str(&data).ok())
            .unwrap_or_default()
    }

    pub fn record(&mut self, id: &str) {
        let entry = self.entries.entry(id.to_string()).or_default();

        entry.count = entry.count.saturating_add(1);
        entry.last_used = now();

        self.save();
    }

    pub fn score(&self, id: &str) -> u32 {
        let Some(entry) = self.entries.get(id) else {
            return 0;
        };

        let frequency = entry.count.min(20) * 3;

        let age = now().saturating_sub(entry.last_used);

        let recency = match age {
            0..=3600 => 40,
            3601..=86400 => 30,
            86401..=604800 => 15,
            _ => 0,
        };

        frequency + recency
    }

    pub fn save(&self) {
        let Some(path) = history_path() else {
            return;
        };

        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }

        if let Ok(data) = serde_json::to_vec(self) {
            let temporary = path.with_extension("tmp");

            if std::fs::write(&temporary, data).is_ok() {
                let _ = std::fs::rename(temporary, path);
            }
        }
    }
}
