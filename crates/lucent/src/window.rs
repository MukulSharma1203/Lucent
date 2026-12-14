use eframe::egui;
use lucent_ui::LucentUI;

use std::{
    io::Read,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

fn find_font() -> Option<PathBuf> {
    #[cfg(target_os = "linux")]
    {
        let output = std::process::Command::new("fc-match")
            .args(["-f", "%{file}", "Inter:style=Regular"])
            .output()
            .ok()?;

        if output.status.success() {
            let path = String::from_utf8_lossy(&output.stdout);
            let path = PathBuf::from(path.trim());

            if path.is_file() {
                return Some(path);
            }
        }
    }

    #[cfg(target_os = "windows")]
    {
        let directory = std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("C:\\Windows"))
            .join("Fonts");

        for name in ["Inter-Regular.ttf", "segoeui.ttf"] {
            let path = directory.join(name);

            if path.is_file() {
                return Some(path);
            }
        }
    }

    None
}

fn configure_fonts(context: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    if let Some(path) = find_font() {
        if let Ok(data) = std::fs::read(path) {
            fonts.font_data.insert(
                "lucent-font".into(),
                Arc::new(egui::FontData::from_owned(data)),
            );

            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .insert(0, "lucent-font".into());
        }
    }

    context.set_fonts(fonts);
}

fn configure_rendering(context: &egui::Context) {
    context.set_visuals(egui::Visuals::dark());

    context.tessellation_options_mut(|options| {
        options.feathering = true;
        options.feathering_size_in_pixels = 1.0;
    });

    configure_fonts(context);
}

struct ManagedWindow {
    ui: LucentUI,
    close_requested: Arc<AtomicBool>,
    received_focus: bool,
    closing: bool,
}

impl ManagedWindow {
    fn new(context: &egui::Context) -> Self {
        let close_requested = Arc::new(AtomicBool::new(false));

        let signal = Arc::clone(&close_requested);

        let repaint_context = context.clone();

        thread::spawn(move || {
            let mut command = [0_u8; 1];

            let _ = std::io::stdin().read_exact(&mut command);

            signal.store(true, Ordering::Release);

            repaint_context.request_repaint();
        });

        Self {
            ui: LucentUI::new(),
            close_requested,
            received_focus: false,
            closing: false,
        }
    }

    fn request_close(&mut self, context: &egui::Context) {
        if self.closing {
            return;
        }

        self.closing = true;

        context.input_mut(|input| {
            input.events.push(egui::Event::Key {
                key: egui::Key::Escape,

                physical_key: Some(egui::Key::Escape),

                pressed: true,
                repeat: false,

                modifiers: egui::Modifiers::NONE,
            });
        });

        context.request_repaint();
    }

    fn check_focus(&mut self, context: &egui::Context) {
        let focused = context.input(|input| input.focused);

        if focused {
            self.received_focus = true;
        } else if self.received_focus {
            self.request_close(context);
        }
    }
}

impl eframe::App for ManagedWindow {
    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        eframe::App::clear_color(&self.ui, visuals)
    }

    fn update(&mut self, context: &egui::Context, frame: &mut eframe::Frame) {
        if self.close_requested.swap(false, Ordering::AcqRel) {
            self.request_close(context);
        }

        self.check_focus(context);

        eframe::App::update(&mut self.ui, context, frame);
    }
}

pub fn run() -> Result<(), String> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Lucent")
            .with_inner_size([850.0, 88.0])
            .with_transparent(true)
            .with_decorations(false)
            .with_resizable(false)
            .with_always_on_top()
            .with_taskbar(false),

        renderer: eframe::Renderer::Glow,

        centered: false,
        vsync: true,
        multisampling: 4,

        ..Default::default()
    };

    eframe::run_native(
        "Lucent",
        options,
        Box::new(|cc| {
            configure_rendering(&cc.egui_ctx);

            Ok(Box::new(ManagedWindow::new(&cc.egui_ctx)))
        }),
    )
    .map_err(|error| error.to_string())
}
