#[cfg(target_os = "windows")]
#[path = "../windows_backdrop.rs"]
mod windows_backdrop;

use eframe::egui::{self, Color32, RichText};

use lucent_core::{
    plugins::{self, Plugin},
    preferences::{self, Preferences},
    workflows::{self, Workflow, WorkflowConfig, WorkflowStep},
};

use lucent_platform::{
    apps::{self, Application},
    detached,
};

use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    General,
    Appearance,
    Search,
    Workflows,
    Plugins,
    Privacy,
    Shortcuts,
    About,
}

struct Settings {
    page: Page,

    preferences: Preferences,

    workflows: WorkflowConfig,
    selected: Option<usize>,

    plugins: Vec<Plugin>,
    selected_plugin: Option<usize>,

    applications: Vec<Application>,

    transfer_path: String,
    plugin_path: String,

    notice: String,
    error: bool,

    test_confirm: bool,
    delete_confirm: bool,
    plugin_remove_confirm: bool,

    worker: Option<Receiver<Result<(), String>>>,

    dirty: bool,
    workflows_dirty: bool,
}

fn new_id() -> String {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_micros();

    format!("workflow-{timestamp}")
}

fn empty_workflow() -> Workflow {
    Workflow {
        id: new_id(),
        title: "New Workflow".into(),
        aliases: Vec::new(),
        description: String::new(),
        steps: vec![WorkflowStep::Application {
            name: String::new(),
        }],
    }
}

fn validate_config(config: &WorkflowConfig) -> Result<(), String> {
    if config.workflows.len() > 100 {
        return Err("A maximum of 100 workflows is supported".into());
    }

    let mut seen = std::collections::HashSet::new();

    for workflow in &config.workflows {
        workflows::validate(workflow).map_err(|error| format!("{}: {error}", workflow.title))?;

        if !seen.insert(&workflow.id) {
            return Err("Duplicate workflow ID".into());
        }
    }

    Ok(())
}

impl Settings {
    fn new(ctx: &egui::Context) -> Self {
        let preferences = Preferences::load();

        match preferences.theme.as_str() {
            "light" => {
                ctx.set_visuals(egui::Visuals::light());
            }

            "dark" => {
                ctx.set_visuals(egui::Visuals::dark());
            }

            _ => {}
        }

        let (workflows, notice, error) = match workflows::load() {
            Ok(config) => (config, String::new(), false),

            Err(error) => (
                WorkflowConfig::default(),
                format!("Could not load workflows: {error}"),
                true,
            ),
        };

        Self {
            page: Page::General,

            preferences,

            workflows,
            selected: None,

            plugins: plugins::load(),
            selected_plugin: None,

            applications: apps::discover(),

            transfer_path: String::new(),
            plugin_path: String::new(),

            notice,
            error,

            test_confirm: false,
            delete_confirm: false,
            plugin_remove_confirm: false,

            worker: None,

            dirty: false,
            workflows_dirty: false,
        }
    }

    fn report(&mut self, result: Result<(), String>, success: &str) {
        match result {
            Ok(()) => {
                self.notice = success.into();
                self.error = false;
            }

            Err(error) => {
                self.notice = error;
                self.error = true;
            }
        }
    }

    fn save_preferences(&mut self) {
        let result = self.preferences.save();

        if result.is_ok() {
            self.dirty = false;
        }

        self.report(result, "Preferences saved");
    }

    fn save_workflows(&mut self) {
        let result = validate_config(&self.workflows).and_then(|_| {
            let path = workflows::config_path().ok_or("Workflow directory unavailable")?;

            preferences::write_json(&path, &self.workflows)
        });

        if result.is_ok() {
            self.workflows_dirty = false;
        }

        self.report(result, "Workflows saved");
    }

    fn general(&mut self, ui: &mut egui::Ui) {
        ui.heading("General");

        ui.add_space(8.0);

        ui.label("Configure Lucent's search behaviour.");

        ui.add_space(20.0);

        ui.label("Search response delay");

        if ui
            .add(egui::Slider::new(&mut self.preferences.search_delay, 0..=250).suffix(" ms"))
            .changed()
        {
            self.dirty = true;
        }

        ui.label("Recommended: 30–50 ms.");

        ui.add_space(20.0);

        if ui.button("Open configuration folder").clicked() {
            let result = preferences::config_directory()
                .ok_or("Configuration directory unavailable".into())
                .and_then(|path| {
                    std::fs::create_dir_all(&path).map_err(|error| error.to_string())?;

                    lucent_platform::files::open(&path)
                });

            self.report(result, "Configuration folder opened");
        }
    }

    fn appearance(&mut self, ui: &mut egui::Ui) {
        ui.heading("Appearance");

        ui.add_space(15.0);

        ui.label("Theme");

        let previous = self.preferences.theme.clone();

        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.preferences.theme, "auto".into(), "System");

            ui.selectable_value(&mut self.preferences.theme, "light".into(), "Light");

            ui.selectable_value(&mut self.preferences.theme, "dark".into(), "Dark");
        });

        if previous != self.preferences.theme {
            self.dirty = true;

            match self.preferences.theme.as_str() {
                "light" => ui.ctx().set_visuals(egui::Visuals::light()),

                "dark" => ui.ctx().set_visuals(egui::Visuals::dark()),

                _ => ui.ctx().set_theme(egui::ThemePreference::System),
            }
        }

        ui.add_space(20.0);

        if ui
            .checkbox(&mut self.preferences.blur, "Enable frosted background blur")
            .changed()
        {
            self.dirty = true;
        }

        if ui
            .checkbox(
                &mut self.preferences.wallpaper_tint,
                "Tint background using desktop wallpaper",
            )
            .changed()
        {
            self.dirty = true;
        }

        ui.add_space(20.0);

        ui.label("Appearance changes apply to the next Spotlight window.");
    }

    fn search_settings(&mut self, ui: &mut egui::Ui) {
        ui.heading("Search");

        ui.add_space(15.0);

        self.dirty |= ui
            .checkbox(
                &mut self.preferences.search_applications,
                "Applications in default search",
            )
            .changed();

        self.dirty |= ui
            .checkbox(
                &mut self.preferences.search_actions,
                "System actions in default search",
            )
            .changed();

        self.dirty |= ui
            .checkbox(
                &mut self.preferences.search_workflows,
                "Custom workflows in default search",
            )
            .changed();

        self.dirty |= ui
            .checkbox(
                &mut self.preferences.search_plugins,
                "Enabled plugins in default search",
            )
            .changed();

        ui.add_space(20.0);

        ui.label(
            "Files and clipboard entries remain restricted \
             to their respective categories.",
        );
    }

    fn workflow_editor(&mut self, ui: &mut egui::Ui) {
        ui.heading("Workflows");

        ui.add_space(10.0);

        ui.horizontal(|ui| {
            if ui.button("+ New Workflow").clicked() {
                self.workflows.workflows.push(empty_workflow());

                self.selected = Some(self.workflows.workflows.len() - 1);

                self.workflows_dirty = true;
                self.delete_confirm = false;
                self.test_confirm = false;
            }

            if ui.button("Save Workflows").clicked() {
                self.save_workflows();
            }
        });

        ui.add_space(10.0);

        egui::ComboBox::from_id_salt("selected-workflow")
            .selected_text(
                self.selected
                    .and_then(|index| self.workflows.workflows.get(index))
                    .map(|workflow| workflow.title.as_str())
                    .unwrap_or("Select a workflow"),
            )
            .width(300.0)
            .show_ui(ui, |ui| {
                for (index, workflow) in self.workflows.workflows.iter().enumerate() {
                    if ui
                        .selectable_value(&mut self.selected, Some(index), &workflow.title)
                        .changed()
                    {
                        self.delete_confirm = false;
                        self.test_confirm = false;
                    }
                }
            });

        ui.separator();

        let Some(index) = self.selected else {
            ui.label("Create or select a workflow to edit.");

            self.workflow_transfer(ui);

            return;
        };

        if index >= self.workflows.workflows.len() {
            self.selected = None;

            return;
        }

        let mut duplicate = false;
        let mut delete = false;
        let mut test = false;

        ui.horizontal(|ui| {
            duplicate = ui.button("Duplicate").clicked();

            if ui
                .button(if self.delete_confirm {
                    "Confirm Delete"
                } else {
                    "Delete"
                })
                .clicked()
            {
                if self.delete_confirm {
                    delete = true;
                } else {
                    self.delete_confirm = true;
                }
            }

            if self.delete_confirm && ui.button("Cancel").clicked() {
                self.delete_confirm = false;
            }
        });

        if delete {
            self.workflows.workflows.remove(index);

            self.selected = None;
            self.delete_confirm = false;
            self.test_confirm = false;
            self.workflows_dirty = true;

            return;
        }

        if duplicate {
            let mut workflow = self.workflows.workflows[index].clone();

            workflow.id = new_id();
            workflow.title.push_str(" Copy");

            self.workflows.workflows.push(workflow);

            self.selected = Some(self.workflows.workflows.len() - 1);

            self.workflows_dirty = true;
            self.test_confirm = false;

            return;
        }

        let workflow = &mut self.workflows.workflows[index];

        let mut changed = false;

        ui.add_space(12.0);

        ui.label("Name");

        changed |= ui.text_edit_singleline(&mut workflow.title).changed();

        ui.label("Description");

        changed |= ui.text_edit_singleline(&mut workflow.description).changed();

        ui.label("Search aliases (comma separated)");

        let mut aliases = workflow.aliases.join(", ");

        if ui.text_edit_singleline(&mut aliases).changed() {
            workflow.aliases = aliases
                .split(',')
                .map(|value| value.trim().to_string())
                .collect();

            changed = true;
        }

        ui.add_space(15.0);

        ui.heading("Actions");

        ui.small("Drag the numbered handle to reorder actions.");

        let count = workflow.steps.len();

        let mut remove = None;
        let mut reorder = None;

        for (position, step) in workflow.steps.iter_mut().enumerate() {
            ui.push_id(position, |ui| {
                let frame = egui::Frame::group(ui.style());

                let (_, dropped) = ui.dnd_drop_zone::<usize, _>(frame, |ui| {
                    ui.horizontal(|ui| {
                        ui.dnd_drag_source(
                            egui::Id::new(("workflow-step", index, position)),
                            position,
                            |ui| {
                                ui.label(RichText::new(format!(":: {}", position + 1,)).strong());
                            },
                        );

                        if ui.button("Up").clicked() && position > 0 {
                            reorder = Some((position, position - 1));
                        }

                        if ui.button("Down").clicked() && position + 1 < count {
                            reorder = Some((position, position + 1));
                        }

                        if ui.button("Remove").clicked() {
                            remove = Some(position);
                        }
                    });

                    let mut kind = match step {
                        WorkflowStep::Application { .. } => 0,
                        WorkflowStep::Website { .. } => 1,
                        WorkflowStep::Control { .. } => 2,
                        WorkflowStep::Command { .. } => 3,
                    };

                    let previous = kind;

                    egui::ComboBox::from_id_salt("step-type")
                        .selected_text(
                            [
                                "Open application",
                                "Open website",
                                "System control",
                                "Terminal command",
                            ][kind],
                        )
                        .show_ui(ui, |ui| {
                            for (value, name) in [
                                (0, "Open application"),
                                (1, "Open website"),
                                (2, "System control"),
                                (3, "Terminal command"),
                            ] {
                                ui.selectable_value(&mut kind, value, name);
                            }
                        });

                    if previous != kind {
                        *step = match kind {
                            0 => WorkflowStep::Application {
                                name: String::new(),
                            },

                            1 => WorkflowStep::Website {
                                url: "https://".into(),
                            },

                            2 => WorkflowStep::Control {
                                query: "volume 50".into(),
                            },

                            _ => WorkflowStep::Command {
                                command: String::new(),
                            },
                        };

                        changed = true;
                    }

                    match step {
                        WorkflowStep::Application { name } => {
                            egui::ComboBox::from_id_salt("application")
                                .selected_text(if name.is_empty() {
                                    "Select application"
                                } else {
                                    name.as_str()
                                })
                                .width(300.0)
                                .show_ui(ui, |ui| {
                                    egui::ScrollArea::vertical()
                                        .max_height(250.0)
                                        .show(ui, |ui| {
                                            for application in &self.applications {
                                                changed |= ui
                                                    .selectable_value(
                                                        name,
                                                        application.launch_id.clone(),
                                                        &application.item.title,
                                                    )
                                                    .changed();
                                            }
                                        });
                                });

                            changed |= ui.text_edit_singleline(name).changed();
                        }

                        WorkflowStep::Website { url } => {
                            changed |= ui.text_edit_singleline(url).changed();
                        }

                        WorkflowStep::Control { query } => {
                            egui::ComboBox::from_id_salt("control-presets")
                                .selected_text("Control presets")
                                .show_ui(ui, |ui| {
                                    for value in [
                                        "volume 50",
                                        "brightness 70",
                                        "mute",
                                        "unmute",
                                        "wifi on",
                                        "wifi off",
                                        "bluetooth on",
                                        "bluetooth off",
                                        "performance mode",
                                        "balanced mode",
                                        "battery saver",
                                    ] {
                                        changed |= ui
                                            .selectable_value(query, value.to_string(), value)
                                            .changed();
                                    }
                                });

                            changed |= ui.text_edit_singleline(query).changed();
                        }

                        WorkflowStep::Command { command } => {
                            changed |= ui.text_edit_singleline(command).changed();

                            ui.small(
                                "Runs in a visible terminal \
                                         after confirmation.",
                            );
                        }
                    }
                });

                if let Some(source) = dropped {
                    if *source != position && *source < count {
                        reorder = Some((*source, position));
                    }
                }
            });

            ui.add_space(6.0);
        }

        if let Some(position) = remove {
            workflow.steps.remove(position);

            changed = true;
        } else if let Some((source, target)) = reorder {
            let step = workflow.steps.remove(source);

            workflow.steps.insert(target, step);

            changed = true;
        }

        if ui
            .add_enabled(workflow.steps.len() < 12, egui::Button::new("+ Add Action"))
            .clicked()
        {
            workflow.steps.push(WorkflowStep::Application {
                name: String::new(),
            });

            changed = true;
        }

        if changed {
            self.workflows_dirty = true;
            self.test_confirm = false;
        }

        ui.add_space(15.0);

        if self.test_confirm {
            ui.colored_label(
                Color32::from_rgb(220, 140, 70),
                "Testing executes the actual workflow actions.",
            );

            ui.horizontal(|ui| {
                if ui.button("Run Workflow").clicked() {
                    test = true;
                }

                if ui.button("Cancel Test").clicked() {
                    self.test_confirm = false;
                }
            });
        } else if ui
            .add_enabled(self.worker.is_none(), egui::Button::new("Test Workflow"))
            .clicked()
        {
            self.test_confirm = true;
        }

        if test {
            let workflow = workflow.clone();

            self.test_confirm = false;

            let (sender, receiver) = mpsc::channel();

            self.worker = Some(receiver);

            let ctx = ui.ctx().clone();

            std::thread::spawn(move || {
                let result = lucent_platform::workflows::execute(&workflow, true);

                let _ = sender.send(result);

                ctx.request_repaint();
            });
        }

        self.workflow_transfer(ui);
    }

    fn workflow_transfer(&mut self, ui: &mut egui::Ui) {
        ui.add_space(20.0);
        ui.separator();

        ui.heading("Import / Export");

        ui.label("JSON file path");

        ui.text_edit_singleline(&mut self.transfer_path);

        ui.horizontal(|ui| {
            if ui.button("Export All").clicked() {
                let path = PathBuf::from(&self.transfer_path);

                let result = validate_config(&self.workflows).and_then(|_| {
                    if path.exists() {
                        return Err("Export file already exists".into());
                    }

                    preferences::write_json(&path, &self.workflows)
                });

                self.report(result, "Workflows exported");
            }

            if ui.button("Import Workflows").clicked() {
                let path = PathBuf::from(&self.transfer_path);

                let result = preferences::read_json::<WorkflowConfig>(&path, 256 * 1024).and_then(
                    |imported| {
                        validate_config(&imported)?;

                        if self.workflows.workflows.len() + imported.workflows.len() > 100 {
                            return Err("Too many workflows".into());
                        }

                        for mut workflow in imported.workflows {
                            workflow.id = new_id();

                            self.workflows.workflows.push(workflow);
                        }

                        self.workflows_dirty = true;

                        Ok(())
                    },
                );

                self.report(result, "Imported. Review and save workflows.");
            }
        });
    }

    fn plugin_manager(&mut self, ui: &mut egui::Ui) {
        ui.heading("Plugins");

        ui.add_space(10.0);

        ui.label("Extend Lucent with local JSON plugins.");

        ui.add_space(10.0);

        ui.horizontal(|ui| {
            ui.label("Plugin file:");

            ui.text_edit_singleline(&mut self.plugin_path);
        });

        if ui.button("Install Plugin").clicked() {
            let result = plugins::install(&PathBuf::from(&self.plugin_path));

            if result.is_ok() {
                self.plugins = plugins::load();
                self.selected_plugin = None;
            }

            self.report(result, "Plugin installed. Disabled until enabled.");
        }

        if ui.button("Reload Plugins").clicked() {
            self.plugins = plugins::load();
            self.selected_plugin = None;
            self.plugin_remove_confirm = false;
        }

        ui.separator();

        let mut toggle = None;

        for (index, plugin) in self.plugins.iter().enumerate() {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    if ui
                        .selectable_label(
                            self.selected_plugin == Some(index),
                            RichText::new(&plugin.name).strong(),
                        )
                        .clicked()
                    {
                        self.selected_plugin = Some(index);
                        self.plugin_remove_confirm = false;
                    }

                    let mut enabled = plugin.enabled;

                    if ui.checkbox(&mut enabled, "Enabled").changed() {
                        toggle = Some((index, enabled));
                    }
                });

                ui.small(format!("Version {} · {}", plugin.version, plugin.author,));

                ui.label(&plugin.description);

                ui.small(format!(
                    "{} providers · {} workflows",
                    plugin.providers.len(),
                    plugin.workflows.len(),
                ));
            });

            ui.add_space(7.0);
        }

        if let Some((index, enabled)) = toggle {
            let mut plugin = self.plugins[index].clone();

            plugin.enabled = enabled;

            let result = plugins::save(&plugin);

            if result.is_ok() {
                self.plugins[index] = plugin;
            }

            self.report(result, "Plugin state updated");
        }

        let selected = self
            .selected_plugin
            .and_then(|index| self.plugins.get(index))
            .cloned();

        if let Some(plugin) = selected {
            ui.separator();

            ui.heading(&plugin.name);

            ui.label("Provided search commands");

            for provider in &plugin.providers {
                ui.label(format!("{} — {}", provider.prefix, provider.endpoint,));
            }

            ui.label("Provided workflows");

            for workflow in &plugin.workflows {
                ui.collapsing(&workflow.title, |ui| {
                    for step in &workflow.steps {
                        match step {
                            WorkflowStep::Application { name } => {
                                ui.label(format!("Open {name}",));
                            }

                            WorkflowStep::Website { url } => {
                                ui.label(url);
                            }

                            WorkflowStep::Control { query } => {
                                ui.label(query);
                            }

                            WorkflowStep::Command { command } => {
                                ui.monospace(command);
                            }
                        }
                    }
                });
            }

            if ui
                .button(if self.plugin_remove_confirm {
                    "Confirm Remove Plugin"
                } else {
                    "Remove Plugin"
                })
                .clicked()
            {
                if self.plugin_remove_confirm {
                    let result = plugins::remove(&plugin.id);

                    if result.is_ok() {
                        self.plugins = plugins::load();
                        self.selected_plugin = None;
                    }

                    self.plugin_remove_confirm = false;

                    self.report(result, "Plugin removed");
                } else {
                    self.plugin_remove_confirm = true;
                }
            }

            if self.plugin_remove_confirm && ui.button("Cancel").clicked() {
                self.plugin_remove_confirm = false;
            }
        }

        if self.plugins.is_empty() {
            ui.label("No plugins installed.");
        }
    }

    fn privacy(&mut self, ui: &mut egui::Ui) {
        ui.heading("Privacy");

        ui.add_space(10.0);

        ui.label("Clipboard history");

        #[cfg(target_os = "linux")]
        {
            let mut enabled = self.preferences.clipboard_enabled;

            if ui
                .checkbox(&mut enabled, "Capture clipboard history")
                .changed()
            {
                let result = std::process::Command::new("gnome-extensions")
                    .args([
                        if enabled { "enable" } else { "disable" },
                        "lucent-clipboard@local",
                    ])
                    .output()
                    .map_err(|error| error.to_string())
                    .and_then(|output| {
                        if output.status.success() {
                            Ok(())
                        } else {
                            Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
                        }
                    });

                if result.is_ok() {
                    self.preferences.clipboard_enabled = enabled;

                    self.dirty = true;
                }

                self.report(result, "Clipboard monitoring updated");
            }
        }

        #[cfg(target_os = "windows")]
        {
            let mut enabled = lucent_platform::windows_clipboard::enabled();

            if ui
                .checkbox(&mut enabled, "Capture clipboard history")
                .changed()
            {
                let result = lucent_platform::windows_clipboard::set_enabled(enabled);

                self.report(result, "Clipboard monitoring updated");
            }
        }

        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        ui.label("Clipboard monitoring unavailable.");

        ui.add_space(10.0);

        ui.label(
            "Clipboard contents are stored locally \
             and are not encrypted.",
        );

        ui.label("Disabling capture does not erase existing history.");

        if ui.button("Open Clipboard Storage").clicked() {
            let result = lucent_platform::clipboard::root()
                .ok_or("Clipboard directory unavailable".into())
                .and_then(|path| lucent_platform::files::open(&path));

            self.report(result, "Clipboard folder opened");
        }
    }

    fn shortcuts(&mut self, ui: &mut egui::Ui) {
        ui.heading("Keyboard Shortcuts");

        ui.add_space(15.0);

        ui.label("Global launcher shortcut");

        ui.monospace("Alt + Space");

        ui.add_space(10.0);

        ui.label("Shortcut command");

        #[cfg(target_os = "linux")]
        ui.monospace("~/.local/bin/lucent toggle");

        #[cfg(target_os = "windows")]
        ui.monospace("lucent-hotkey.exe");

        if ui.button("Open Keyboard Settings").clicked() {
            #[cfg(target_os = "linux")]
            let result = match lucent_platform::desktop::current() {
                lucent_platform::desktop::Desktop::Kde => {
                    detached::run("systemsettings", ["kcm_keys"])
                }

                lucent_platform::desktop::Desktop::Gnome => {
                    detached::run("gnome-control-center", ["keyboard"])
                }

                _ => Err("Use your desktop's native shortcut settings.".into()),
            };

            #[cfg(not(target_os = "linux"))]
            let result: Result<(), String> =
                Err("Native shortcut configuration is not available yet".into());

            self.report(result, "Keyboard settings opened");
        }

        ui.add_space(20.0);

        for (key, action) in [
            ("Up / Down", "Navigate results"),
            ("Enter", "Open or select result"),
            ("Left / Right", "Choose confirmation"),
            ("Escape", "Close Lucent"),
        ] {
            ui.horizontal(|ui| {
                ui.monospace(key);
                ui.label(action);
            });
        }
    }

    fn about(&mut self, ui: &mut egui::Ui) {
        ui.heading("Lucent");

        ui.label(format!("Version {}", lucent_core::APP_VERSION,));

        ui.add_space(15.0);

        ui.label(
            "A lightweight, open-source desktop search \
             and productivity launcher.",
        );

        ui.label("Built with Rust and egui.");

        ui.add_space(10.0);

        ui.label(format!(
            "Platform: {:?}",
            lucent_platform::current_platform(),
        ));

        ui.label(format!(
            "Desktop: {}",
            lucent_platform::desktop_environment(),
        ));
    }
}

impl eframe::App for Settings {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let message = self.worker.as_ref().map(|receiver| receiver.try_recv());

        match message {
            Some(Ok(result)) => {
                self.worker = None;

                self.report(result, "Workflow executed");
            }

            Some(Err(mpsc::TryRecvError::Disconnected)) => {
                self.worker = None;

                self.report(Err("Workflow worker failed".into()), "");
            }

            _ => {}
        }

        egui::SidePanel::left("settings-navigation")
            .exact_width(185.0)
            .resizable(false)
            .show(ctx, |ui| {
                ui.add_space(20.0);

                ui.heading("Lucent");

                ui.small("Settings");

                ui.add_space(25.0);

                for (page, name) in [
                    (Page::General, "General"),
                    (Page::Appearance, "Appearance"),
                    (Page::Search, "Search"),
                    (Page::Workflows, "Workflows"),
                    (Page::Plugins, "Plugins"),
                    (Page::Privacy, "Privacy"),
                    (Page::Shortcuts, "Shortcuts"),
                    (Page::About, "About"),
                ] {
                    if ui.selectable_label(self.page == page, name).clicked() {
                        self.page = page;
                    }

                    ui.add_space(8.0);
                }
            });

        egui::TopBottomPanel::bottom("settings-footer").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(self.dirty, egui::Button::new("Save Preferences"))
                    .clicked()
                {
                    self.save_preferences();
                }

                if self.workflows_dirty {
                    if ui.button("Save Workflows").clicked() {
                        self.save_workflows();
                    }
                }

                if self.worker.is_some() {
                    ui.spinner();

                    ui.label("Running workflow");
                }

                if !self.notice.is_empty() {
                    let color = if self.error {
                        Color32::from_rgb(220, 95, 95)
                    } else {
                        ui.visuals().text_color()
                    };

                    ui.colored_label(color, &self.notice);
                }
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.add_space(15.0);

                match self.page {
                    Page::General => self.general(ui),

                    Page::Appearance => self.appearance(ui),

                    Page::Search => self.search_settings(ui),

                    Page::Workflows => self.workflow_editor(ui),

                    Page::Plugins => self.plugin_manager(ui),

                    Page::Privacy => self.privacy(ui),

                    Page::Shortcuts => self.shortcuts(ui),

                    Page::About => self.about(ui),
                }

                ui.add_space(20.0);
            });
        });
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Lucent Settings")
            .with_inner_size([900.0, 650.0])
            .with_min_inner_size([720.0, 480.0]),

        renderer: eframe::Renderer::Glow,

        vsync: true,

        ..Default::default()
    };

    eframe::run_native(
        "Lucent Settings",
        options,
        Box::new(|cc| {
            #[cfg(target_os = "windows")]
            if Preferences::load().blur {
                windows_backdrop::enable(cc);
            }

            Ok(Box::new(Settings::new(&cc.egui_ctx)))
        }),
    )
}
