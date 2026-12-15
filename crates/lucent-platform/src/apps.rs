use lucent_core::{SearchCategory, search::SearchItem};

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone)]
pub struct Application {
    pub item: SearchItem,
    pub icon_path: Option<PathBuf>,
    pub executable: String,
    pub launch_id: String,
}

pub struct AppIcon {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

#[cfg(target_os = "linux")]
fn data_directories() -> Vec<PathBuf> {
    let mut roots = Vec::new();

    if let Some(home) = std::env::var_os("HOME") {
        let home = PathBuf::from(home);

        roots.push(home.join(".local/share"));

        roots.push(home.join(".local/share/flatpak/exports/share"));
    }

    if let Some(data) = std::env::var_os("XDG_DATA_HOME") {
        roots.insert(0, PathBuf::from(data));
    }

    let directories =
        std::env::var_os("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into());

    roots.extend(std::env::split_paths(&directories));

    roots.push(PathBuf::from("/var/lib/flatpak/exports/share"));

    roots
}

#[cfg(target_os = "linux")]
fn resolve_icon(name: &str, roots: &[PathBuf]) -> Option<PathBuf> {
    let direct = PathBuf::from(name);

    if direct.is_absolute() && direct.is_file() {
        return Some(direct);
    }

    let themes = ["hicolor", "Adwaita", "Papirus", "breeze"];

    let sizes = [
        "64x64", "48x48", "128x128", "256x256", "scalable", "96x96", "32x32", "512x512", "24x24",
        "16x16",
    ];

    let extensions = ["png", "svg", "xpm"];

    for root in roots {
        for theme in themes {
            for size in sizes {
                for extension in extensions {
                    let path = root
                        .join("icons")
                        .join(theme)
                        .join(size)
                        .join("apps")
                        .join(format!("{name}.{extension}"));

                    if path.is_file() {
                        return Some(path);
                    }
                }
            }
        }

        for extension in extensions {
            let path = root.join("pixmaps").join(format!("{name}.{extension}"));

            if path.is_file() {
                return Some(path);
            }
        }
    }

    None
}

#[cfg(target_os = "linux")]
pub fn discover() -> Vec<Application> {
    use gio::prelude::*;

    let roots = data_directories();

    let mut seen = HashSet::new();
    let mut applications = Vec::new();

    for app in gio::AppInfo::all() {
        if !app.should_show() {
            continue;
        }

        let Some(id) = app.id() else {
            continue;
        };

        let id = id.to_string();

        if !seen.insert(id.clone()) {
            continue;
        }

        let title = app.display_name().to_string();

        if title.trim().is_empty() {
            continue;
        }

        let description = app.description().map(|s| s.to_string()).unwrap_or_default();

        let executable = app.executable().to_string_lossy().into_owned();

        let icon_path = app.icon().and_then(|icon| {
            if let Some(file_icon) = icon.downcast_ref::<gio::FileIcon>() {
                return file_icon.file().path();
            }

            if let Some(themed_icon) = icon.downcast_ref::<gio::ThemedIcon>() {
                for name in themed_icon.names() {
                    if let Some(path) = resolve_icon(name.as_str(), &roots) {
                        return Some(path);
                    }
                }
            }

            None
        });

        let mut keywords = format!("{id} {executable}");

        if let Some(desktop) = app.downcast_ref::<gio::DesktopAppInfo>() {
            for keyword in desktop.keywords() {
                keywords.push(' ');
                keywords.push_str(keyword.as_str());
            }
        }

        applications.push(Application {
            item: SearchItem {
                id: format!("app:{id}"),
                title,
                description,
                keywords,
                category: SearchCategory::Applications,
            },
            icon_path,
            executable,
            launch_id: id,
        });
    }

    applications.sort_by(|a, b| {
        a.item
            .title
            .to_lowercase()
            .cmp(&b.item.title.to_lowercase())
    });

    applications
}

#[cfg(target_os = "windows")]
pub fn discover() -> Vec<Application> {
    let mut directories = Vec::new();

    for variable in ["APPDATA", "PROGRAMDATA"] {
        if let Some(root) = std::env::var_os(variable) {
            directories.push(PathBuf::from(root).join("Microsoft/Windows/Start Menu/Programs"));
        }
    }

    let mut applications = Vec::new();
    let mut seen = HashSet::new();

    for directory in directories {
        scan_windows_directory(&directory, &mut applications, &mut seen);
    }

    applications.sort_by(|a, b| {
        a.item
            .title
            .to_lowercase()
            .cmp(&b.item.title.to_lowercase())
    });

    applications
}

#[cfg(target_os = "windows")]
fn scan_windows_directory(
    directory: &Path,
    applications: &mut Vec<Application>,
    seen: &mut HashSet<PathBuf>,
) {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };

    for entry in entries.flatten() {
        let path = entry.path();

        let Ok(file_type) = entry.file_type() else {
            continue;
        };

        if file_type.is_dir() {
            scan_windows_directory(&path, applications, seen);

            continue;
        }

        if path
            .extension()
            .and_then(|s| s.to_str())
            .map(|s| s.eq_ignore_ascii_case("lnk"))
            != Some(true)
        {
            continue;
        }

        if !seen.insert(path.clone()) {
            continue;
        }

        let Some(title) = path.file_stem() else {
            continue;
        };

        let title = title.to_string_lossy().into_owned();

        let launch_id = path.to_string_lossy().into_owned();

        applications.push(Application {
            item: SearchItem {
                id: format!("app:{launch_id}"),
                title,
                description: "Windows application".into(),
                keywords: launch_id.clone(),
                category: SearchCategory::Applications,
            },
            icon_path: Some(path.clone()),
            executable: launch_id.clone(),
            launch_id,
        });
    }
}

#[cfg(target_os = "linux")]
pub fn launch(app: &Application) -> Result<(), String> {
    let program = crate::desktop::first_available(&["gtk-launch", "gtk-launch-3.0"]);

    if let Some(program) = program {
        return crate::detached::run(&program, [&app.launch_id]);
    }

    let desktop_file =
        find_desktop_file(&app.launch_id).ok_or("Application desktop file not found")?;

    crate::detached::run(
        "gio",
        [std::ffi::OsStr::new("launch"), desktop_file.as_os_str()],
    )
}

#[cfg(target_os = "linux")]
fn find_desktop_file(id: &str) -> Option<std::path::PathBuf> {
    use std::path::PathBuf;

    let mut directories = Vec::new();

    if let Some(data) = std::env::var_os("XDG_DATA_HOME") {
        directories.push(PathBuf::from(data));
    } else if let Some(home) = std::env::var_os("HOME") {
        directories.push(PathBuf::from(home).join(".local/share"));
    }

    let data_dirs =
        std::env::var_os("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into());

    directories.extend(std::env::split_paths(&data_dirs));

    for directory in directories {
        let candidate = directory.join("applications").join(id);

        if candidate.is_file() {
            return Some(candidate);
        }
    }

    None
}

#[cfg(target_os = "windows")]
pub fn launch(app: &Application) -> Result<(), String> {
    std::process::Command::new("explorer.exe")
        .arg(&app.launch_id)
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

#[cfg(target_os = "linux")]
pub fn load_icon(path: &Path, size: i32) -> Option<AppIcon> {
    let pixbuf = gdk_pixbuf::Pixbuf::from_file_at_scale(path, size, size, true).ok()?;

    let width = pixbuf.width() as usize;
    let height = pixbuf.height() as usize;
    let stride = pixbuf.rowstride() as usize;

    let channels = pixbuf.n_channels() as usize;

    if channels != 3 && channels != 4 {
        return None;
    }

    let bytes = pixbuf.read_pixel_bytes();
    let bytes = bytes.as_ref();

    let mut rgba = Vec::with_capacity(width * height * 4);

    for y in 0..height {
        for x in 0..width {
            let offset = y * stride + x * channels;

            let pixel = bytes.get(offset..offset + channels)?;

            rgba.extend_from_slice(&pixel[..3]);

            rgba.push(if channels == 4 { pixel[3] } else { 255 });
        }
    }

    Some(AppIcon {
        width,
        height,
        rgba,
    })
}

#[cfg(target_os = "windows")]
pub fn load_icon(path: &std::path::Path, size: i32) -> Option<AppIcon> {
    let icon = file_icon_provider::get_file_icon(path, size.clamp(16, 256) as u16).ok()?;

    Some(AppIcon {
        width: icon.width as usize,
        height: icon.height as usize,
        rgba: icon.pixels,
    })
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn discover() -> Vec<Application> {
    Vec::new()
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn launch(_: &Application) -> Result<(), String> {
    Err("Unsupported platform".into())
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn load_icon(_: &Path, _: i32) -> Option<AppIcon> {
    None
}
