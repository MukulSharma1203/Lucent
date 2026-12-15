use crate::{
    SearchCategory,
    preferences::{config_directory, read_json, write_json},
    quick::{QuickKind, QuickResult},
    search::SearchItem,
    web::website_result,
    workflows::{self, Workflow},
};

use serde::{Deserialize, Serialize};

use std::{
    fs,
    path::{Path, PathBuf},
};

use url::Url;

const MAX_SIZE: u64 = 256 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebProvider {
    pub name: String,
    pub prefix: String,
    pub endpoint: String,
    pub parameter: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Plugin {
    pub id: String,
    pub name: String,

    #[serde(default)]
    pub author: String,

    #[serde(default)]
    pub description: String,

    pub version: String,

    #[serde(default)]
    pub enabled: bool,

    #[serde(default)]
    pub providers: Vec<WebProvider>,

    #[serde(default)]
    pub workflows: Vec<Workflow>,
}

pub fn directory() -> Option<PathBuf> {
    Some(config_directory()?.join("plugins"))
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub fn validate(plugin: &Plugin) -> Result<(), String> {
    if !valid_id(&plugin.id) {
        return Err("Invalid plugin ID".into());
    }

    if plugin.name.trim().is_empty() || plugin.name.chars().count() > 100 {
        return Err("Invalid plugin name".into());
    }

    if plugin.providers.len() > 30 || plugin.workflows.len() > 50 {
        return Err("Plugin exceeds action limit".into());
    }

    for provider in &plugin.providers {
        if provider.name.trim().is_empty()
            || provider.prefix.is_empty()
            || provider.prefix.len() > 32
            || !provider
                .prefix
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            || provider.parameter.is_empty()
            || provider.parameter.len() > 64
        {
            return Err("Invalid web provider".into());
        }

        let url = Url::parse(&provider.endpoint).map_err(|error| error.to_string())?;

        if url.scheme() != "https"
            || url.host_str().is_none()
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return Err("Plugin providers require valid HTTPS endpoints".into());
        }
    }

    let mut seen = std::collections::HashSet::new();

    for workflow in &plugin.workflows {
        workflows::validate(workflow)?;

        if !seen.insert(&workflow.id) {
            return Err("Duplicate workflow ID in plugin".into());
        }
    }

    Ok(())
}

pub fn load() -> Vec<Plugin> {
    let Some(directory) = directory() else {
        return Vec::new();
    };

    let Ok(entries) = fs::read_dir(directory) else {
        return Vec::new();
    };

    let mut plugins = Vec::new();

    for entry in entries.flatten().take(100) {
        let path = entry.path();

        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }

        if !entry
            .file_type()
            .map(|kind| kind.is_file())
            .unwrap_or(false)
        {
            continue;
        }

        let Ok(plugin) = read_json::<Plugin>(&path, MAX_SIZE) else {
            continue;
        };

        if validate(&plugin).is_err() {
            continue;
        }

        if path.file_stem().and_then(|s| s.to_str()) != Some(plugin.id.as_str()) {
            continue;
        }

        plugins.push(plugin);
    }

    plugins.sort_by(|a, b| a.name.cmp(&b.name));

    plugins
}

pub fn save(plugin: &Plugin) -> Result<(), String> {
    validate(plugin)?;

    let path = directory()
        .ok_or("Plugin directory unavailable")?
        .join(format!("{}.json", plugin.id));

    write_json(&path, plugin)
}

pub fn install(path: &Path) -> Result<(), String> {
    let mut plugin: Plugin = read_json(path, MAX_SIZE)?;

    validate(&plugin)?;

    let destination = directory()
        .ok_or("Plugin directory unavailable")?
        .join(format!("{}.json", plugin.id));

    if destination.exists() {
        return Err("Plugin already installed. Remove it first.".into());
    }

    // Imported plugins are always disabled initially.
    plugin.enabled = false;

    save(&plugin)
}

pub fn remove(id: &str) -> Result<(), String> {
    if !valid_id(id) {
        return Err("Invalid plugin ID".into());
    }

    let path = directory()
        .ok_or("Plugin directory unavailable")?
        .join(format!("{id}.json"));

    fs::remove_file(path).map_err(|error| error.to_string())
}

pub fn search(query: &str, category: SearchCategory) -> Vec<(QuickResult, u32)> {
    if !matches!(category, SearchCategory::All | SearchCategory::Actions) {
        return Vec::new();
    }

    let query = query.trim();

    let lower = query.to_lowercase();

    let mut results = Vec::new();

    for plugin in load() {
        if !plugin.enabled {
            continue;
        }

        for provider in &plugin.providers {
            let prefix = format!("{} ", provider.prefix.to_lowercase(),);

            if !lower.starts_with(&prefix) {
                continue;
            }

            let text = query[prefix.len()..].trim();

            if text.is_empty() {
                continue;
            }

            let Ok(mut url) = Url::parse(&provider.endpoint) else {
                continue;
            };

            url.query_pairs_mut().append_pair(&provider.parameter, text);

            let result = website_result(
                format!("Search {} for {}", provider.name, text,),
                url.to_string(),
                format!("Plugin · {}", plugin.name),
            );

            results.push((result, 8500));
        }

        for workflow in &plugin.workflows {
            let exact = workflow.title.eq_ignore_ascii_case(query)
                || workflow
                    .aliases
                    .iter()
                    .any(|alias| alias.eq_ignore_ascii_case(query));

            let list = category == SearchCategory::Actions && query.is_empty();

            if !exact && !list {
                continue;
            }

            let detail = workflow
                .steps
                .iter()
                .enumerate()
                .map(|(index, step)| {
                    let description = match step {
                        workflows::WorkflowStep::Application { name } => format!("Open {name}"),

                        workflows::WorkflowStep::Website { url } => format!("Open {url}"),

                        workflows::WorkflowStep::Control { query } => query.clone(),

                        workflows::WorkflowStep::Command { command } => format!("Run: {command}"),
                    };

                    format!("{}. {}", index + 1, description)
                })
                .collect::<Vec<_>>()
                .join("\n");

            // Require confirmation for every imported workflow.
            let result = QuickResult {
                item: SearchItem {
                    id: format!("plugin:{}:{}", plugin.id, workflow.id,),

                    title: workflow.title.clone(),

                    description: format!("Plugin · {}", plugin.name,),

                    keywords: workflow.aliases.join(" "),

                    category: SearchCategory::Actions,
                },

                kind: QuickKind::Workflow(workflow.clone()),

                detail,

                button: "Continue".into(),

                confirmation: true,

                symbol: "FLOW".into(),
            };

            results.push((result, if exact { 8500 } else { 450 }));
        }
    }

    results
}
