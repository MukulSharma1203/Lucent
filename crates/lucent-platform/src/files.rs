use lucent_core::{SearchCategory, search::SearchItem};

use serde::{Deserialize, Serialize};

use std::{
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use walkdir::{DirEntry, WalkDir};

const MAX_ENTRIES: usize = 100_000;
const INDEX_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileEntry {
    pub path: PathBuf,
    pub name: String,
    pub directory: bool,
    pub extension: String,
    pub size: u64,
    pub modified: u64,
}

#[derive(Serialize, Deserialize)]
struct StoredIndex {
    version: u32,
    root: PathBuf,
    entries: Vec<FileEntry>,
}

impl FileEntry {
    pub fn kind(&self) -> String {
        if self.directory {
            return "Folder".into();
        }

        match self.extension.as_str() {
            "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "svg" | "tiff" => "Image".into(),

            "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" => "Video".into(),

            "mp3" | "wav" | "flac" | "ogg" | "m4a" => "Audio".into(),

            "pdf" => "PDF Document".into(),

            "doc" | "docx" => "Word Document".into(),

            "xls" | "xlsx" => "Spreadsheet".into(),

            "ppt" | "pptx" => "Presentation".into(),

            "zip" | "tar" | "gz" | "xz" | "7z" | "rar" => "Archive".into(),

            "rs" | "py" | "cpp" | "c" | "java" | "js" | "ts" | "go" | "html" | "css" | "json"
            | "toml" | "yaml" | "yml" => "Source Code".into(),

            "txt" | "md" | "log" => "Text Document".into(),

            "" => "File".into(),

            extension => format!("{} File", extension.to_uppercase(),),
        }
    }

    pub fn search_item(&self) -> SearchItem {
        let parent = self
            .path
            .parent()
            .map(|path| path.to_string_lossy().into_owned())
            .unwrap_or_default();

        SearchItem {
            id: format!("file:{}", self.path.to_string_lossy(),),

            title: self.name.clone(),

            description: parent.clone(),

            keywords: format!("{} {} {}", self.kind(), self.extension, parent,),

            category: SearchCategory::Files,
        }
    }

    pub fn size_label(&self) -> String {
        if self.directory {
            return "Folder".into();
        }

        format_size(self.size)
    }

    pub fn modified_label(&self) -> String {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        if self.modified == 0 {
            return "Unknown".into();
        }

        let age = now.saturating_sub(self.modified);

        match age {
            0..=59 => "Just now".into(),

            60..=3599 => format!("{} min ago", age / 60),

            3600..=86399 => format!("{} hr ago", age / 3600),

            86400..=172799 => "Yesterday or 1 day ago".into(),

            172800..=2591999 => format!("{} days ago", age / 86400),

            2592000..=31535999 => format!("{} months ago", age / 2592000),

            _ => format!("{} years ago", age / 31536000),
        }
    }
}

pub fn format_size(size: u64) -> String {
    let units = ["B", "KB", "MB", "GB", "TB"];

    let mut value = size as f64;
    let mut index = 0;

    while value >= 1024.0 && index < units.len() - 1 {
        value /= 1024.0;
        index += 1;
    }

    if index == 0 {
        format!("{} B", size)
    } else {
        format!("{value:.1} {}", units[index])
    }
}

pub fn home_directory() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("USERPROFILE").map(PathBuf::from)
    }

    #[cfg(not(target_os = "windows"))]
    {
        std::env::var_os("HOME").map(PathBuf::from)
    }
}

fn cache_directory() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    let root = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Cache");

    #[cfg(not(target_os = "windows"))]
    let root = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| home_directory().map(|p| p.join(".cache")))?;

    let path = root.join("lucent");

    std::fs::create_dir_all(&path).ok()?;

    Some(path)
}

fn index_path() -> Option<PathBuf> {
    Some(cache_directory()?.join("files-v1.json"))
}

fn allowed(entry: &DirEntry) -> bool {
    if entry.depth() == 0 {
        return true;
    }

    let name = entry.file_name().to_string_lossy();

    if name.starts_with('.') {
        return false;
    }

    if entry.file_type().is_dir() {
        return !matches!(
            name.to_ascii_lowercase().as_str(),
            "node_modules"
                | "target"
                | "build"
                | "dist"
                | "__pycache__"
                | "venv"
                | "appdata"
                | "vendor"
                | "proc"
                | "sys"
                | "dev"
        );
    }

    true
}

pub fn scan() -> Vec<FileEntry> {
    let Some(root) = home_directory() else {
        return Vec::new();
    };

    let mut entries = Vec::new();

    let iterator = WalkDir::new(root)
        .min_depth(1)
        .max_depth(20)
        .follow_links(false)
        .same_file_system(true)
        .into_iter()
        .filter_entry(allowed);

    for entry in iterator.filter_map(Result::ok) {
        if entries.len() >= MAX_ENTRIES {
            break;
        }

        let file_type = entry.file_type();

        if !file_type.is_file() && !file_type.is_dir() {
            continue;
        }

        let path = entry.path().to_path_buf();

        let name = entry.file_name().to_string_lossy().into_owned();

        let extension = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();

        let metadata = entry.metadata().ok();

        let size = metadata.as_ref().map(|m| m.len()).unwrap_or(0);

        let modified = metadata
            .and_then(|m| m.modified().ok())
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map(|duration| duration.as_secs())
            .unwrap_or(0);

        entries.push(FileEntry {
            path,
            name,
            directory: file_type.is_dir(),
            extension,
            size,
            modified,
        });
    }

    entries
}

pub fn load_index() -> Vec<FileEntry> {
    let Some(path) = index_path() else {
        return Vec::new();
    };

    let Ok(file) = std::fs::File::open(path) else {
        return Vec::new();
    };

    let reader = std::io::BufReader::new(file);

    let Ok(index) = serde_json::from_reader::<_, StoredIndex>(reader) else {
        return Vec::new();
    };

    if index.version != INDEX_VERSION || Some(&index.root) != home_directory().as_ref() {
        return Vec::new();
    }

    index.entries
}

pub fn save_index(entries: &[FileEntry]) {
    let Some(path) = index_path() else {
        return;
    };

    let Some(root) = home_directory() else {
        return;
    };

    let temporary = path.with_extension("tmp");

    let Ok(file) = std::fs::File::create(&temporary) else {
        return;
    };

    let index = StoredIndex {
        version: INDEX_VERSION,
        root,
        entries: entries.to_vec(),
    };

    let mut writer = std::io::BufWriter::new(file);

    use std::io::Write;

    if serde_json::to_writer(&mut writer, &index).is_ok() && writer.flush().is_ok() {
        drop(writer);

        let _ = std::fs::rename(&temporary, &path);
    } else {
        drop(writer);

        let _ = std::fs::remove_file(temporary);
    }
}

pub fn index_is_fresh() -> bool {
    index_path()
        .and_then(|path| std::fs::metadata(path).ok())
        .and_then(|metadata| metadata.modified().ok())
        .and_then(|modified| modified.elapsed().ok())
        .map(|age| age.as_secs() < 300)
        .unwrap_or(false)
}

pub fn open(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Err("This file no longer exists".into());
    }

    #[cfg(target_os = "linux")]
    {
        use gio::prelude::*;

        let file = gio::File::for_path(path);

        return gio::AppInfo::launch_default_for_uri(
            file.uri().as_str(),
            None::<&gio::AppLaunchContext>,
        )
        .map_err(|error| error.to_string());
    }

    #[cfg(target_os = "windows")]
    {
        return std::process::Command::new("explorer.exe")
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|error| error.to_string());
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        Err("Unsupported platform".into())
    }
}

pub fn reveal(path: &Path) -> Result<(), String> {
    if path.is_dir() {
        return open(path);
    }

    match path.parent() {
        Some(parent) => open(parent),
        None => Err("Parent folder unavailable".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_size_formatting() {
        assert_eq!(format_size(1024), "1.0 KB");
        assert_eq!(format_size(1048576), "1.0 MB");
    }
}
