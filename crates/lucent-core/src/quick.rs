use crate::{
    SearchCategory,
    calculator::calculate,
    history::UsageHistory,
    search::{SearchEngine, SearchItem},
};

use url::Url;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemAction {
    LucentSettings,
    Lock,
    Sleep,
    Restart,
    Shutdown,
    Logout,
    Settings,
    Wifi,
    Bluetooth,
    Display,
    Sound,
    Power,
    Terminal,
}

#[derive(Debug, Clone)]
pub enum QuickKind {
    Copy(String),
    System(SystemAction),
    Website(String),
    Command(String),
    Control(crate::controls::ControlAction),
    Workflow(crate::workflows::Workflow),
}

#[derive(Debug, Clone)]
pub struct QuickResult {
    pub item: SearchItem,
    pub kind: QuickKind,
    pub detail: String,
    pub button: String,
    pub confirmation: bool,
    pub symbol: String,
}

#[derive(Clone, Copy)]
struct ActionDefinition {
    id: &'static str,
    title: &'static str,
    aliases: &'static str,
    description: &'static str,
    symbol: &'static str,
    action: SystemAction,
    confirmation: bool,
}

const ACTIONS: &[ActionDefinition] = &[
    ActionDefinition {
        id: "lock",
        title: "Lock Screen",
        aliases: "lock|lock screen|lock computer|lock pc",
        description: "Lock your current desktop session",
        symbol: "LOCK",
        action: SystemAction::Lock,
        confirmation: false,
    },
    ActionDefinition {
        id: "lucent-settings",
        title: "Lucent Settings",
        aliases: "lucent settings|lucent preferences|configure lucent",
        description: "Customize Lucent, workflows and plugins",
        symbol: "⚙",
        action: SystemAction::LucentSettings,
        confirmation: false,
    },
    ActionDefinition {
        id: "sleep",
        title: "Sleep",
        aliases: "sleep|suspend|sleep computer",
        description: "Put your computer to sleep",
        symbol: "ZZZ",
        action: SystemAction::Sleep,
        confirmation: true,
    },
    ActionDefinition {
        id: "logout",
        title: "Log Out",
        aliases: "logout|log out|sign out|signout|end session",
        description: "Log out of your current session. Save your work first.",
        symbol: "OUT",
        action: SystemAction::Logout,
        confirmation: true,
    },
    ActionDefinition {
        id: "restart",
        title: "Restart Computer",
        aliases: "restart|reboot|restart computer",
        description: "Restart the computer. Save your work first.",
        symbol: "↻",
        action: SystemAction::Restart,
        confirmation: true,
    },
    ActionDefinition {
        id: "shutdown",
        title: "Shut Down",
        aliases: "shutdown|shut down|power off|poweroff",
        description: "Power off the computer. Save your work first.",
        symbol: "⏻",
        action: SystemAction::Shutdown,
        confirmation: true,
    },
    ActionDefinition {
        id: "settings",
        title: "System Settings",
        aliases: "settings|system settings|preferences",
        description: "Open system settings",
        symbol: "⚙",
        action: SystemAction::Settings,
        confirmation: false,
    },
    ActionDefinition {
        id: "wifi",
        title: "Wi-Fi Settings",
        aliases: "wifi|wi-fi|wifi settings|network settings|internet settings",
        description: "Manage wireless networks",
        symbol: "WiFi",
        action: SystemAction::Wifi,
        confirmation: false,
    },
    ActionDefinition {
        id: "bluetooth",
        title: "Bluetooth Settings",
        aliases: "bluetooth|bluetooth settings|bt settings",
        description: "Manage Bluetooth devices",
        symbol: "BT",
        action: SystemAction::Bluetooth,
        confirmation: false,
    },
    ActionDefinition {
        id: "display",
        title: "Display Settings",
        aliases: "display|display settings|monitor settings|resolution",
        description: "Manage displays and resolution",
        symbol: "▣",
        action: SystemAction::Display,
        confirmation: false,
    },
    ActionDefinition {
        id: "sound",
        title: "Sound Settings",
        aliases: "sound|sound settings|audio settings",
        description: "Manage audio devices and volume",
        symbol: "♪",
        action: SystemAction::Sound,
        confirmation: false,
    },
    ActionDefinition {
        id: "power",
        title: "Power Settings",
        aliases: "power settings|battery settings|power mode",
        description: "Manage power and battery settings",
        symbol: "PWR",
        action: SystemAction::Power,
        confirmation: false,
    },
    ActionDefinition {
        id: "terminal",
        title: "Open Terminal",
        aliases: "terminal|open terminal|shell",
        description: "Open a new terminal window",
        symbol: ">_",
        action: SystemAction::Terminal,
        confirmation: false,
    },
];

fn from_definition(definition: &ActionDefinition) -> QuickResult {
    QuickResult {
        item: SearchItem {
            id: format!("action:{}", definition.id,),

            title: definition.title.into(),

            description: definition.description.into(),

            keywords: definition.aliases.replace('|', " "),

            category: SearchCategory::Actions,
        },

        kind: QuickKind::System(definition.action),

        detail: definition.description.into(),

        button: if definition.confirmation {
            "Continue".into()
        } else {
            "Run Action".into()
        },

        confirmation: definition.confirmation,

        symbol: definition.symbol.into(),
    }
}

fn website_result(title: String, address: String) -> QuickResult {
    QuickResult {
        item: SearchItem {
            id: format!("website:{address}"),
            title,
            description: "Open in default browser".into(),
            keywords: String::new(),
            category: SearchCategory::Actions,
        },

        detail: address.clone(),

        kind: QuickKind::Website(address),

        button: "Open Website".into(),

        confirmation: false,

        symbol: "WEB".into(),
    }
}

fn parse_website(query: &str) -> Option<String> {
    if query.contains(char::is_whitespace) {
        return None;
    }

    let explicit = query.starts_with("https://") || query.starts_with("http://");

    let address = if explicit {
        query.to_string()
    } else {
        format!("https://{query}")
    };

    let url = Url::parse(&address).ok()?;

    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return None;
    }

    if !explicit {
        let domain = url.domain()?;

        let (_, suffix) = domain.rsplit_once('.')?;

        let known = matches!(
            suffix,
            "com"
                | "org"
                | "net"
                | "edu"
                | "gov"
                | "io"
                | "dev"
                | "app"
                | "ai"
                | "in"
                | "co"
                | "uk"
                | "me"
                | "info"
                | "xyz"
                | "tech"
        );

        if !known {
            return None;
        }
    }

    Some(url.to_string())
}

fn dynamic_result(query: &str) -> Option<QuickResult> {
    let query = query.trim();
    if let Some(result) = crate::controls::result(query) {
        return Some(result);
    }

    if let Some(result) = crate::web::search(query) {
        return Some(result);
    }

    if let Some(command) = query.strip_prefix('>') {
        let command = command.trim();

        if command.is_empty()
            || command.chars().count() > 240
            || command.chars().any(char::is_control)
        {
            return None;
        }

        return Some(QuickResult {
            item: SearchItem {
                id: format!("command:{command}"),
                title: "Run Terminal Command".into(),
                description: command.into(),
                keywords: String::new(),
                category: SearchCategory::Actions,
            },

            kind: QuickKind::Command(command.into()),

            detail: command.into(),

            button: "Continue".into(),

            confirmation: true,

            symbol: ">_".into(),
        });
    }

    if let Some(calculation) = calculate(query) {
        return Some(QuickResult {
            item: SearchItem {
                id: "calculator:current".into(),

                title: calculation.result.clone(),

                description: calculation.description.clone(),

                keywords: String::new(),

                category: SearchCategory::Actions,
            },

            kind: QuickKind::Copy(calculation.result),

            detail: calculation.expression,

            button: "Copy Result".into(),

            confirmation: false,

            symbol: "=".into(),
        });
    }

    let lower = query.to_lowercase();

    for prefix in ["google ", "search ", "web "] {
        if lower.starts_with(prefix) {
            let text = query[prefix.len()..].trim();

            if text.is_empty() {
                return None;
            }

            let mut url = Url::parse("https://www.google.com/search").ok()?;

            url.query_pairs_mut().append_pair("q", text);

            return Some(website_result(
                format!("Search for {text}"),
                url.to_string(),
            ));
        }
    }

    if let Some(address) = parse_website(query) {
        return Some(website_result(format!("Open {query}"), address));
    }

    None
}

pub fn search(
    query: &str,
    category: SearchCategory,
    history: &UsageHistory,
) -> Vec<(QuickResult, u32)> {
    if !matches!(category, SearchCategory::All | SearchCategory::Actions) {
        return Vec::new();
    }

    let smart_query = crate::smart::normalize_action(query);

    let normalized = smart_query.trim().to_lowercase();

    if let Some(result) = dynamic_result(&smart_query) {
        return vec![(result, 10000)];
    }

    let definitions: Vec<QuickResult> = ACTIONS.iter().map(from_definition).collect();

    let mut results = Vec::new();

    if category == SearchCategory::All {
        for (definition, result) in ACTIONS.iter().zip(definitions) {
            if definition
                .aliases
                .split('|')
                .any(|alias| alias == normalized)
            {
                results.push((result, 3000));
            }
        }

        return results;
    }

    let items: Vec<SearchItem> = definitions
        .iter()
        .map(|result| result.item.clone())
        .collect();

    let mut engine = SearchEngine::new();

    let matches = engine.search(&items, &smart_query, SearchCategory::Actions, history, 30);

    for result in matches {
        results.push((definitions[result.index].clone(), result.score));
    }

    results
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calculation_in_default_search() {
        let results = search("2+2", SearchCategory::All, &UsageHistory::default());

        assert_eq!(results[0].0.item.title, "4");
    }

    #[test]
    fn unrelated_queries_do_not_show_actions() {
        assert!(search("chrome", SearchCategory::All, &UsageHistory::default(),).is_empty());
    }

    #[test]
    fn restart_requires_confirmation() {
        let results = search("restart", SearchCategory::All, &UsageHistory::default());

        assert!(results[0].0.confirmation);
    }

    #[test]
    fn terminal_commands_require_confirmation() {
        let result = dynamic_result("> echo hello").unwrap();

        assert!(result.confirmation);
    }

    #[test]
    fn file_names_are_not_websites() {
        assert!(parse_website("report.pdf").is_none());
    }

    #[test]
    fn website_detection() {
        assert_eq!(parse_website("github.com").unwrap(), "https://github.com/",);
    }

    #[test]
    fn application_category_excludes_actions() {
        assert!(
            search(
                "2+2",
                SearchCategory::Applications,
                &UsageHistory::default(),
            )
            .is_empty()
        );
    }
}
