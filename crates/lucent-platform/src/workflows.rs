use lucent_core::{
    controls,
    quick::QuickKind,
    workflows::{self, Workflow, WorkflowStep},
};

use crate::{
    actions,
    apps::{self, Application},
};

enum PreparedStep {
    Application(Application),

    Action(QuickKind),
}

fn prepare(workflow: &Workflow) -> Result<Vec<PreparedStep>, String> {
    workflows::validate(workflow)?;

    let requires_apps = workflow
        .steps
        .iter()
        .any(|step| matches!(step, WorkflowStep::Application { .. }));

    let applications = if requires_apps {
        apps::discover()
    } else {
        Vec::new()
    };

    let mut prepared = Vec::new();

    for step in &workflow.steps {
        match step {
            WorkflowStep::Application { name } => {
                let name = name.trim();

                let mut matches = applications.iter().filter(|application| {
                    application.launch_id.eq_ignore_ascii_case(name)
                        || application.item.title.eq_ignore_ascii_case(name)
                        || application.item.id.eq_ignore_ascii_case(name)
                });

                let application = matches
                    .next()
                    .ok_or_else(|| format!("Application not found: {name}"))?;

                if matches.next().is_some() {
                    return Err(format!(
                        "Ambiguous application: {name}. Use its exact desktop ID."
                    ));
                }

                prepared.push(PreparedStep::Application(application.clone()));
            }

            WorkflowStep::Website { url } => {
                let address = lucent_core::web::validate_url(url).ok_or("Invalid website URL")?;

                prepared.push(PreparedStep::Action(QuickKind::Website(address)));
            }

            WorkflowStep::Control { query } => {
                let action = controls::parse(query)
                    .ok_or_else(|| format!("Invalid system control: {query}"))?;

                prepared.push(PreparedStep::Action(QuickKind::Control(action)));
            }

            WorkflowStep::Command { command } => {
                prepared.push(PreparedStep::Action(QuickKind::Command(command.clone())));
            }
        }
    }

    Ok(prepared)
}

pub fn execute(workflow: &Workflow, confirmed: bool) -> Result<(), String> {
    if workflows::requires_confirmation(workflow) && !confirmed {
        return Err("Explicit workflow confirmation required".into());
    }

    let prepared = prepare(workflow)?;

    let total = prepared.len();

    for (index, step) in prepared.iter().enumerate() {
        let result = match step {
            PreparedStep::Application(application) => apps::launch(application),

            PreparedStep::Action(kind) => actions::execute(kind, confirmed),
        };

        if let Err(error) = result {
            return Err(format!("Step {}/{} failed: {}", index + 1, total, error,));
        }
    }

    Ok(())
}
