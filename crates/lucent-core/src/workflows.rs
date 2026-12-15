use crate::{
    SearchCategory,
    controls::{self, ControlAction},
    quick::{QuickKind, QuickResult},
    search::SearchItem,
    web::validate_url,
};

use serde::{Deserialize, Serialize};

use std::{fs, path::PathBuf};

const MAX_CONFIG_SIZE: u64 = 256 * 1024;
const MAX_WORKFLOWS: usize = 100;
const MAX_STEPS: usize = 12;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WorkflowStep {
    Application { name: String },

    Website { url: String },

    Control { query: String },

    Command { command: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Workflow {
    pub id: String,

    pub title: String,

    #[serde(default)]
    pub aliases: Vec<String>,

    #[serde(default)]
    pub description: String,

    pub steps: Vec<WorkflowStep>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct WorkflowConfig {
    #[serde(default)]
    pub workflows: Vec<Workflow>,
}

pub fn config_path() -> Option<PathBuf> {
    #[cfg(target_os = "linux")]
    {
        let root = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME")
                    .map(PathBuf::from)
                    .map(|path| path.join(".config"))
            })?;

        Some(root.join("lucent/workflows.json"))
    }

    #[cfg(target_os = "windows")]
    {
        let root = std::env::var_os("APPDATA")?;

        Some(PathBuf::from(root).join("lucent/workflows.json"))
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        None
    }
}

pub fn load() -> Result<WorkflowConfig, String> {
    let path = config_path().ok_or("Configuration directory unavailable")?;

    let metadata = match fs::metadata(&path) {
        Ok(metadata) => metadata,

        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(WorkflowConfig::default());
        }

        Err(error) => return Err(error.to_string()),
    };

    if metadata.len() > MAX_CONFIG_SIZE {
        return Err("Workflow configuration is too large".into());
    }

    let data = fs::read(&path).map_err(|error| error.to_string())?;

    let config: WorkflowConfig =
        serde_json::from_slice(&data).map_err(|error| error.to_string())?;

    if config.workflows.len() > MAX_WORKFLOWS {
        return Err("Too many custom workflows".into());
    }

    Ok(config)
}

pub fn validate(workflow: &Workflow) -> Result<(), String> {
    if workflow.id.is_empty()
        || workflow.id.len() > 64
        || !workflow
            .id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err("Invalid workflow ID".into());
    }

    if workflow.title.trim().is_empty()
        || workflow.title.chars().count() > 100
        || workflow.title.chars().any(char::is_control)
    {
        return Err("Invalid workflow title".into());
    }

    if workflow.steps.is_empty() || workflow.steps.len() > MAX_STEPS {
        return Err("A workflow must contain 1–12 steps".into());
    }

    for step in &workflow.steps {
        match step {
            WorkflowStep::Application { name } => {
                if name.trim().is_empty()
                    || name.chars().count() > 200
                    || name.chars().any(char::is_control)
                {
                    return Err("Invalid application name".into());
                }
            }

            WorkflowStep::Website { url } => {
                if url.len() > 4096 || validate_url(url).is_none() {
                    return Err("Invalid website URL".into());
                }
            }

            WorkflowStep::Control { query } => {
                if controls::parse(query).is_none() {
                    return Err(format!("Unknown system control: {query}"));
                }
            }

            WorkflowStep::Command { command } => {
                if command.trim().is_empty()
                    || command.chars().count() > 240
                    || command.chars().any(char::is_control)
                {
                    return Err("Invalid terminal command".into());
                }
            }
        }
    }

    Ok(())
}

pub fn requires_confirmation(workflow: &Workflow) -> bool {
    workflow.steps.iter().any(|step| {
        matches!(
            step,
            WorkflowStep::Control { .. } | WorkflowStep::Command { .. }
        )
    })
}

fn step_description(step: &WorkflowStep) -> String {
    match step {
        WorkflowStep::Application { name } => {
            format!("Open {name}")
        }

        WorkflowStep::Website { url } => {
            format!("Open {url}")
        }

        WorkflowStep::Control { query } => {
            if let Some(action) = controls::parse(query) {
                match action {
                    ControlAction::Volume(value) => {
                        format!("Set volume to {value}%")
                    }

                    ControlAction::Brightness(value) => {
                        format!("Set brightness to {value}%")
                    }

                    _ => query.clone(),
                }
            } else {
                query.clone()
            }
        }

        WorkflowStep::Command { command } => {
            format!("Run: {command}")
        }
    }
}

fn result(workflow: Workflow) -> QuickResult {
    let confirmation = requires_confirmation(&workflow);

    let detail = workflow
        .steps
        .iter()
        .enumerate()
        .map(|(index, step)| format!("{}. {}", index + 1, step_description(step),))
        .collect::<Vec<_>>()
        .join("\n");

    let description = if workflow.description.trim().is_empty() {
        format!("Custom workflow · {} steps", workflow.steps.len(),)
    } else {
        workflow.description.clone()
    };

    QuickResult {
        item: SearchItem {
            id: format!("workflow:{}", workflow.id),

            title: workflow.title.clone(),

            description,

            keywords: workflow.aliases.join(" "),

            category: SearchCategory::Actions,
        },

        kind: QuickKind::Workflow(workflow),

        detail,

        button: if confirmation {
            "Continue".into()
        } else {
            "Run Workflow".into()
        },

        confirmation,

        symbol: "FLOW".into(),
    }
}

pub fn search(query: &str, category: SearchCategory) -> Vec<(QuickResult, u32)> {
    if !matches!(category, SearchCategory::All | SearchCategory::Actions) {
        return Vec::new();
    }

    let query = query.trim().to_lowercase();

    let explicit =
        query == "workflows" || query == "custom commands" || query.starts_with("workflow ");

    let search_text = query.strip_prefix("workflow ").unwrap_or(&query);

    let Ok(config) = load() else {
        return Vec::new();
    };

    let mut results = Vec::new();

    let mut seen = std::collections::HashSet::new();

    for workflow in config.workflows {
        if validate(&workflow).is_err() || !seen.insert(workflow.id.clone()) {
            continue;
        }

        let title = workflow.title.to_lowercase();

        let exact = title == search_text
            || workflow
                .aliases
                .iter()
                .any(|alias| alias.trim().to_lowercase() == search_text);

        let partial = !search_text.is_empty()
            && (title.contains(search_text)
                || workflow
                    .aliases
                    .iter()
                    .any(|alias| alias.to_lowercase().contains(search_text)));

        let list_all = query == "workflows"
            || query == "custom commands"
            || (category == SearchCategory::Actions && query.is_empty());

        let score = if exact && !search_text.is_empty() {
            9000
        } else if list_all {
            500
        } else if partial && (explicit || category == SearchCategory::Actions) {
            1200
        } else {
            continue;
        };

        results.push((result(workflow), score));
    }

    results
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_url() {
        let workflow = Workflow {
            id: "test".into(),
            title: "Test".into(),
            aliases: Vec::new(),
            description: String::new(),
            steps: vec![WorkflowStep::Website {
                url: "javascript:alert(1)".into(),
            }],
        };

        assert!(validate(&workflow).is_err());
    }

    #[test]
    fn command_requires_confirmation() {
        let workflow = Workflow {
            id: "terminal".into(),
            title: "Terminal".into(),
            aliases: Vec::new(),
            description: String::new(),
            steps: vec![WorkflowStep::Command {
                command: "echo hello".into(),
            }],
        };

        assert!(validate(&workflow).is_ok());
        assert!(requires_confirmation(&workflow));
    }
}
