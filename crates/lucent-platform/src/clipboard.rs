use std::{
    fs,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

const MAX_UNPINNED: usize = 100;
const MAX_UNPINNED_BYTES: u64 = 128 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct ClipboardEntry {
    pub id: String,
    pub path: PathBuf,
    pub title: String,
    pub text: Option<String>,
    pub image: bool,
    pub pinned: bool,
    pub size: u64,
    pub modified: u64,
}

pub fn root() -> Option<PathBuf> {
    #[cfg(target_os = "linux")]
    {
        let directory = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME")
                    .map(PathBuf::from)
                    .map(|path| path.join(".local/share"))
            })?;

        Some(directory.join("lucent/clipboard"))
    }

    #[cfg(target_os = "windows")]
    {
        Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("lucent/clipboard"))
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        None
    }
}

fn valid_id(id: &str) -> bool {
    let Some((hash, extension)) = id.split_once('.') else {
        return false;
    };

    hash.len() == 64
        && hash
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        && matches!(extension, "txt" | "png" | "jpg" | "webp")
}

fn pin_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();

    name.push(".pin");

    PathBuf::from(name)
}

fn entry_path(id: &str) -> Option<PathBuf> {
    if !valid_id(id) {
        return None;
    }

    Some(root()?.join("entries").join(id))
}

fn read_entries(load_text: bool) -> Vec<ClipboardEntry> {
    let Some(directory) = root().map(|p| p.join("entries")) else {
        return Vec::new();
    };

    let Ok(entries) = fs::read_dir(directory) else {
        return Vec::new();
    };

    let mut history = Vec::new();

    for entry in entries.flatten() {
        let id = entry.file_name().to_string_lossy().into_owned();

        if !valid_id(&id) {
            continue;
        }

        let path = entry.path();

        let Ok(metadata) = fs::symlink_metadata(&path) else {
            continue;
        };

        if !metadata.is_file() {
            continue;
        }

        let image = !id.ends_with(".txt");
        let size = metadata.len();

        let limit = if image { 8 * 1024 * 1024 } else { 128 * 1024 };

        if size == 0 || size > limit {
            continue;
        }

        let text = if !image && load_text {
            match fs::read_to_string(&path) {
                Ok(text) => Some(text),
                Err(_) => continue,
            }
        } else {
            None
        };

        let title = if image {
            format!(
                "Copied {} image",
                path.extension()
                    .and_then(|s| s.to_str())
                    .unwrap_or("image")
                    .to_uppercase(),
            )
        } else if let Some(text) = &text {
            let title: String = text
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .take(100)
                .collect();

            if title.is_empty() {
                "Copied text".into()
            } else {
                title
            }
        } else {
            "Copied text".into()
        };

        let modified = metadata
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map(|duration| duration.as_millis() as u64)
            .unwrap_or(0);

        history.push(ClipboardEntry {
            id,
            pinned: pin_path(&path).is_file(),
            path,
            title,
            text,
            image,
            size,
            modified,
        });
    }

    history.sort_unstable_by(|a, b| {
        b.pinned
            .cmp(&a.pinned)
            .then_with(|| b.modified.cmp(&a.modified))
            .then_with(|| a.id.cmp(&b.id))
    });

    history
}

pub fn load() -> Vec<ClipboardEntry> {
    read_entries(true)
}

pub fn prune() {
    let history = read_entries(false);

    let mut count = 0;
    let mut total = 0_u64;

    for entry in history {
        if entry.pinned {
            continue;
        }

        count += 1;
        total = total.saturating_add(entry.size);

        if count > MAX_UNPINNED || total > MAX_UNPINNED_BYTES {
            if !pin_path(&entry.path).is_file() {
                let _ = fs::remove_file(&entry.path);
            }
        }
    }
}

pub fn toggle_pin(id: &str) -> Result<bool, String> {
    let path = entry_path(id).ok_or("Invalid clipboard entry")?;

    if !path.is_file() {
        return Err("Clipboard entry no longer exists".into());
    }

    let pin = pin_path(&path);

    if pin.exists() {
        fs::remove_file(pin).map_err(|e| e.to_string())?;

        prune();

        Ok(false)
    } else {
        fs::write(pin, []).map_err(|e| e.to_string())?;

        Ok(true)
    }
}

pub fn delete(id: &str) -> Result<(), String> {
    let path = entry_path(id).ok_or("Invalid clipboard entry")?;

    fs::remove_file(&path).map_err(|e| e.to_string())?;

    let _ = fs::remove_file(pin_path(&path));

    Ok(())
}

pub fn clear_unpinned() -> Result<(), String> {
    for entry in read_entries(false) {
        if !entry.pinned && !pin_path(&entry.path).is_file() {
            delete(&entry.id)?;
        }
    }

    Ok(())
}

#[cfg(target_os = "linux")]
pub fn restore(id: &str) -> Result<(), String> {
    if !valid_id(id) {
        return Err("Invalid clipboard entry".into());
    }

    let output = std::process::Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--dest",
            "org.gnome.Shell",
            "--object-path",
            "/org/lucent/Clipboard",
            "--method",
            "org.lucent.Clipboard.Restore",
            "--timeout",
            "3",
        ])
        .arg(id)
        .output()
        .map_err(|error| error.to_string())?;

    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }

    let response = String::from_utf8_lossy(&output.stdout);

    if response.trim() == "(true,)" {
        Ok(())
    } else {
        Err("Clipboard restoration failed".into())
    }
}

#[cfg(target_os = "windows")]
pub fn restore(id: &str) -> Result<(), String> {
    let path = entry_path(id).ok_or("Invalid clipboard entry")?;

    crate::windows_clipboard::restore_path(&path)
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn restore(_: &str) -> Result<(), String> {
    Err("Unsupported clipboard platform".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_ids() {
        assert!(!valid_id("../test.txt"));
        assert!(!valid_id("sample.txt"));
    }

    #[test]
    fn accepts_valid_ids() {
        let id = format!("{}.png", "a".repeat(64));

        assert!(valid_id(&id));
    }
}
