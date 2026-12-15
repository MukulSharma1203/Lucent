use crate::{
    SearchCategory,
    history::UsageHistory,
    search::{SearchEngine, SearchItem, SearchResult},
};

fn clean(query: &str) -> String {
    query
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn percentage(value: &str) -> Option<u8> {
    let value = value
        .trim()
        .trim_end_matches("percent")
        .trim_end_matches('%')
        .trim()
        .parse::<u8>()
        .ok()?;

    (value <= 100).then_some(value)
}

pub fn normalize_action(query: &str) -> String {
    let normalized = clean(query);

    let direct = match normalized.as_str() {
        "lock my computer" | "lock my pc" | "lock the screen" => "lock screen",

        "restart my computer" | "restart my pc" | "reboot my computer" => "restart",

        "shut down my computer"
        | "shutdown my computer"
        | "turn off my computer"
        | "turn off my pc" => "shutdown",

        "log me out" | "sign me out" | "logout of my computer" => "logout",

        "put my computer to sleep" | "put my pc to sleep" | "sleep mode" => "sleep",

        "turn off wifi" | "turn off wi-fi" | "disable wifi" | "disable wi-fi" => "wifi off",

        "turn on wifi" | "turn on wi-fi" | "enable wifi" | "enable wi-fi" => "wifi on",

        "turn off bluetooth" | "disable bluetooth" => "bluetooth off",

        "turn on bluetooth" | "enable bluetooth" => "bluetooth on",

        "mute my audio" | "mute sound" | "turn off sound" => "mute",

        "unmute my audio" | "unmute sound" | "turn on sound" => "unmute",

        "increase volume" | "turn up volume" | "turn up the volume" => "volume up",

        "decrease volume" | "turn down volume" | "turn down the volume" => "volume down",

        "increase brightness" | "make screen brighter" => "brightness up",

        "decrease brightness" | "dim screen" | "dim the screen" => "brightness down",

        "enable battery saver" | "enable power saving" | "low power mode" => "battery saver",

        "enable performance mode" | "maximum performance" => "performance mode",

        "enable balanced mode" => "balanced mode",

        "open settings" | "open system settings" => "settings",

        "open wifi settings" | "open network settings" => "wifi settings",

        "open bluetooth settings" => "bluetooth settings",

        "open display settings" => "display settings",

        "open sound settings" => "sound settings",

        _ => "",
    };

    if !direct.is_empty() {
        return direct.into();
    }

    for control in ["volume", "brightness"] {
        for prefix in [
            format!("set {control} to "),
            format!("set the {control} to "),
            format!("change {control} to "),
            format!("change the {control} to "),
        ] {
            if let Some(value) = normalized.strip_prefix(&prefix) {
                if let Some(value) = percentage(value) {
                    return format!("{control} {value}");
                }
            }
        }

        for (verb, sign) in [
            ("increase", "+"),
            ("raise", "+"),
            ("decrease", "-"),
            ("reduce", "-"),
            ("lower", "-"),
        ] {
            for prefix in [
                format!("{verb} {control} by "),
                format!("{verb} the {control} by "),
            ] {
                if let Some(value) = normalized.strip_prefix(&prefix) {
                    if let Some(value) = percentage(value) {
                        return format!("{control} {sign}{value}");
                    }
                }
            }
        }
    }

    query.trim().into()
}

pub fn normalize_application(query: &str) -> String {
    let normalized = clean(query);

    for prefix in ["open ", "launch ", "start ", "run "] {
        if let Some(value) = normalized.strip_prefix(prefix) {
            return value.trim().into();
        }
    }

    normalized
}

fn compact(value: &str) -> String {
    value
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn initials(value: &str) -> String {
    value
        .split(|c: char| !c.is_alphanumeric())
        .filter_map(|word| word.chars().next())
        .flat_map(char::to_lowercase)
        .collect()
}

fn application_aliases(title: &str) -> &'static [&'static str] {
    match compact(title).as_str() {
        "visualstudiocode" => &["vscode", "vs code", "vsc"],

        "vscodium" => &["vsc", "codium", "vs codium"],

        "googlechrome" => &["chrome", "gc"],

        "bravewebbrowser" | "bravebrowser" => &["brave", "br"],

        "firefox" | "firefoxwebbrowser" => &["ff", "mozilla"],

        "gnomeconsole" | "console" | "ptyxis" => &["terminal", "shell"],

        "nautilus" | "files" => &["file manager", "file explorer"],

        "gnomecontrolcenter" | "settings" => &["system settings", "control center"],

        _ => &[],
    }
}

pub fn search(
    engine: &mut SearchEngine,
    items: &[SearchItem],
    query: &str,
    category: SearchCategory,
    history: &UsageHistory,
    limit: usize,
) -> Vec<SearchResult> {
    if !matches!(category, SearchCategory::All | SearchCategory::Applications) {
        return engine.search(items, query, category, history, limit);
    }

    let normalized = normalize_application(query);

    let mut results = engine.search(items, &normalized, category, history, limit);

    if normalized.is_empty() || limit == 0 {
        return results;
    }

    let compact_query = compact(&normalized);

    if compact_query.is_empty() {
        return results;
    }

    for (index, item) in items.iter().enumerate() {
        if item.category != SearchCategory::Applications {
            continue;
        }

        let title = clean(&item.title);

        let mut score = 0_u32;

        if title == normalized {
            score = 2800;
        } else if compact(&title) == compact_query {
            score = 2700;
        } else if application_aliases(&item.title)
            .iter()
            .any(|alias| compact(alias) == compact_query)
        {
            score = 2600;
        } else if compact_query.len() >= 2
            && compact_query.len() <= 6
            && initials(&title) == compact_query
        {
            score = 2500;
        }

        if score == 0 {
            continue;
        }

        score += history.score(&item.id).min(100);

        if let Some(result) = results.iter_mut().find(|result| result.index == index) {
            result.score = result.score.max(score);
        } else {
            results.push(SearchResult { index, score });
        }
    }

    results.sort_unstable_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| items[a.index].title.cmp(&items[b.index].title))
            .then_with(|| a.index.cmp(&b.index))
    });

    results.truncate(limit);

    results
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn natural_volume() {
        assert_eq!(normalize_action("set volume to 50"), "volume 50",);
    }

    #[test]
    fn natural_brightness() {
        assert_eq!(
            normalize_action("increase brightness by 20"),
            "brightness +20",
        );
    }

    #[test]
    fn natural_wifi() {
        assert_eq!(normalize_action("turn off wifi"), "wifi off",);
    }

    #[test]
    fn application_prefix() {
        assert_eq!(normalize_application("open Chrome"), "chrome",);
    }

    #[test]
    fn abbreviation() {
        assert_eq!(initials("Visual Studio Code"), "vsc",);
    }

    #[test]
    fn preserve_command() {
        assert_eq!(normalize_action("> echo Hello"), "> echo Hello",);
    }

    #[test]
    fn preserve_website() {
        assert_eq!(
            normalize_action("https://example.com/ABC"),
            "https://example.com/ABC",
        );
    }
}
