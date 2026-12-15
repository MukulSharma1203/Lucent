use lucent_core::{
    quick::QuickResult,
    web::{validate_url, website_result},
};

use serde_json::Value;

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    process::Command,
};

const MAX_RESULTS: usize = 30;
const MAX_HISTORY: usize = 5000;
const MAX_BOOKMARK_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BrowserMode {
    Bookmarks,
    History,
}

struct BrowserEntry {
    title: String,
    url: String,
    browser: String,
}

pub fn parse_query(query: &str) -> Option<(BrowserMode, &str)> {
    let query = query.trim();

    let lower = query.to_lowercase();

    if lower == "bookmarks" {
        return Some((BrowserMode::Bookmarks, ""));
    }

    if lower == "history" {
        return Some((BrowserMode::History, ""));
    }

    for prefix in ["bookmarks ", "bookmark ", "bm "] {
        if lower.starts_with(prefix) {
            return Some((BrowserMode::Bookmarks, query[prefix.len()..].trim()));
        }
    }

    for prefix in ["history ", "browser history "] {
        if lower.starts_with(prefix) {
            return Some((BrowserMode::History, query[prefix.len()..].trim()));
        }
    }

    None
}

fn chromium_roots() -> Vec<(String, PathBuf)> {
    let mut roots = Vec::new();

    #[cfg(target_os = "linux")]
    {
        if let Some(home) = crate::files::home_directory() {
            let config = std::env::var_os("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join(".config"));

            for (name, directory) in [
                ("Chrome", "google-chrome"),
                ("Chromium", "chromium"),
                ("Brave", "BraveSoftware/Brave-Browser"),
                ("Brave Origin", "BraveSoftware/Brave-Origin"),
                ("Edge", "microsoft-edge"),
                ("Vivaldi", "vivaldi"),
            ] {
                roots.push((name.into(), config.join(directory)));
            }

            for (name, id, directory) in [
                ("Chrome", "com.google.Chrome", "google-chrome"),
                ("Chromium", "org.chromium.Chromium", "chromium"),
                ("Brave", "com.brave.Browser", "BraveSoftware/Brave-Browser"),
                ("Edge", "com.microsoft.Edge", "microsoft-edge"),
                ("Vivaldi", "com.vivaldi.Vivaldi", "vivaldi"),
            ] {
                roots.push((
                    name.into(),
                    home.join(".var/app")
                        .join(id)
                        .join("config")
                        .join(directory),
                ));
            }
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Some(root) = std::env::var_os("LOCALAPPDATA") {
            let root = PathBuf::from(root);

            for (name, directory) in [
                ("Chrome", "Google/Chrome/User Data"),
                ("Chromium", "Chromium/User Data"),
                ("Brave", "BraveSoftware/Brave-Browser/User Data"),
                ("Edge", "Microsoft/Edge/User Data"),
                ("Vivaldi", "Vivaldi/User Data"),
            ] {
                roots.push((name.into(), root.join(directory)));
            }
        }
    }

    if let Some(path) = std::env::var_os("LUCENT_BROWSER_PROFILE") {
        roots.push(("Custom Browser".into(), PathBuf::from(path)));
    }

    roots
}

fn firefox_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();

    #[cfg(target_os = "linux")]
    {
        if let Some(home) = crate::files::home_directory() {
            roots.push(home.join(".mozilla/firefox"));

            roots.push(home.join(".var/app/org.mozilla.firefox/.mozilla/firefox"));

            roots.push(home.join(".config/mozilla/firefox"));
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Some(root) = std::env::var_os("APPDATA") {
            roots.push(PathBuf::from(root).join("Mozilla/Firefox/Profiles"));
        }
    }

    roots
}

fn chromium_profiles(root: &Path) -> Vec<PathBuf> {
    let mut profiles = Vec::new();

    if root.join("Bookmarks").is_file() || root.join("History").is_file() {
        profiles.push(root.to_path_buf());
    }

    let Ok(entries) = std::fs::read_dir(root) else {
        return profiles;
    };

    for entry in entries.flatten().take(64) {
        let name = entry.file_name();

        let name = name.to_string_lossy();

        if name == "Default" || name.starts_with("Profile ") {
            if entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false) {
                profiles.push(entry.path());
            }
        }
    }

    profiles
}

fn matches_query(title: &str, address: &str, query: &str) -> bool {
    if query.is_empty() {
        return true;
    }

    let searchable = format!("{} {}", title.to_lowercase(), address.to_lowercase(),);

    query
        .split_whitespace()
        .all(|word| searchable.contains(word))
}

fn add_entry(
    entries: &mut Vec<BrowserEntry>,
    title: &str,
    address: &str,
    browser: &str,
    query: &str,
) {
    if entries.len() >= 20000 {
        return;
    }

    let Some(address) = validate_url(address) else {
        return;
    };

    if !matches_query(title, &address, query) {
        return;
    }

    entries.push(BrowserEntry {
        title: if title.trim().is_empty() {
            address.clone()
        } else {
            title.chars().take(240).collect()
        },

        url: address,

        browser: browser.into(),
    });
}

fn walk_bookmarks(
    node: &Value,
    browser: &str,
    query: &str,
    entries: &mut Vec<BrowserEntry>,
    depth: usize,
) {
    if depth > 64 {
        return;
    }

    if let Some(address) = node.get("url").and_then(Value::as_str) {
        let title = node.get("name").and_then(Value::as_str).unwrap_or_default();

        add_entry(entries, title, address, browser, query);
    }

    if let Some(children) = node.get("children").and_then(Value::as_array) {
        for child in children {
            walk_bookmarks(child, browser, query, entries, depth + 1);
        }
    }
}

fn read_bookmarks(path: &Path, browser: &str, query: &str, entries: &mut Vec<BrowserEntry>) {
    let Ok(metadata) = std::fs::metadata(path) else {
        return;
    };

    if metadata.len() > MAX_BOOKMARK_BYTES {
        return;
    }

    let Ok(data) = std::fs::read(path) else {
        return;
    };

    let Ok(value) = serde_json::from_slice::<Value>(&data) else {
        return;
    };

    let Some(roots) = value.get("roots").and_then(Value::as_object) else {
        return;
    };

    for root in roots.values() {
        walk_bookmarks(root, browser, query, entries, 0);
    }
}

fn read_database(
    path: &Path,
    browser: &str,
    query: &str,
    sql: &str,
    entries: &mut Vec<BrowserEntry>,
) {
    if !path.is_file() {
        return;
    }

    let Ok(output) = Command::new("sqlite3")
        .args(["-batch", "-readonly", "-json", "-cmd", ".timeout 200"])
        .arg(path)
        .arg(sql)
        .output()
    else {
        return;
    };

    if !output.status.success() || output.stdout.len() > 32 * 1024 * 1024 {
        return;
    }

    let Ok(rows) = serde_json::from_slice::<Vec<Value>>(&output.stdout) else {
        return;
    };

    for row in rows {
        let Some(address) = row.get("url").and_then(Value::as_str) else {
            continue;
        };

        let title = row.get("title").and_then(Value::as_str).unwrap_or_default();

        add_entry(entries, title, address, browser, query);
    }
}

pub fn search(mode: BrowserMode, query: &str) -> Vec<(QuickResult, u32)> {
    let query = query.to_lowercase();

    let mut entries = Vec::new();

    for (browser, root) in chromium_roots() {
        for profile in chromium_profiles(&root) {
            match mode {
                BrowserMode::Bookmarks => {
                    read_bookmarks(&profile.join("Bookmarks"), &browser, &query, &mut entries);
                }

                BrowserMode::History => {
                    let sql = format!(
                        "SELECT substr(title,1,512) AS title, \
                         substr(url,1,4096) AS url \
                         FROM urls \
                         WHERE url LIKE 'http%' \
                         ORDER BY last_visit_time DESC \
                         LIMIT {MAX_HISTORY};"
                    );

                    read_database(
                        &profile.join("History"),
                        &browser,
                        &query,
                        &sql,
                        &mut entries,
                    );
                }
            }
        }
    }

    for root in firefox_roots() {
        let Ok(profiles) = std::fs::read_dir(root) else {
            continue;
        };

        for profile in profiles.flatten().take(32) {
            let database = profile.path().join("places.sqlite");

            let sql = match mode {
                BrowserMode::Bookmarks => format!(
                    "SELECT substr(COALESCE(b.title,p.title,''),1,512) AS title, \
                     substr(p.url,1,4096) AS url \
                     FROM moz_bookmarks b \
                     JOIN moz_places p ON p.id=b.fk \
                     WHERE b.type=1 AND p.url LIKE 'http%' \
                     ORDER BY b.lastModified DESC \
                     LIMIT {MAX_HISTORY};"
                ),

                BrowserMode::History => format!(
                    "SELECT substr(title,1,512) AS title, \
                     substr(url,1,4096) AS url \
                     FROM moz_places \
                     WHERE last_visit_date IS NOT NULL \
                     AND url LIKE 'http%' \
                     ORDER BY last_visit_date DESC \
                     LIMIT {MAX_HISTORY};"
                ),
            };

            read_database(&database, "Firefox", &query, &sql, &mut entries);
        }
    }

    let mut seen = HashSet::new();

    entries.retain(|entry| seen.insert(entry.url.clone()));

    let mut results: Vec<(QuickResult, u32)> = entries
        .into_iter()
        .enumerate()
        .map(|(index, entry)| {
            let title = entry.title.to_lowercase();

            let score = if !query.is_empty() && title == query {
                15000
            } else if !query.is_empty() && title.starts_with(&query) {
                14000
            } else if !query.is_empty() && title.contains(&query) {
                13000
            } else {
                12000
            };

            let score = score - (index.min(500) as u32);

            let description = format!(
                "{} · {}",
                if mode == BrowserMode::Bookmarks {
                    "Bookmark"
                } else {
                    "Browser History"
                },
                entry.browser,
            );

            (website_result(entry.title, entry.url, description), score)
        })
        .collect();

    results.sort_unstable_by(|a, b| b.1.cmp(&a.1));

    results.truncate(MAX_RESULTS);

    results
}
