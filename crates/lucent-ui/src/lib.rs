use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Id, Pos2, Rect, Sense, Stroke, StrokeKind,
    vec2,
};

use lucent_core::{AppState, SearchCategory};
use std::time::Instant;

const WIDTH: f32 = 850.0;
const COLLAPSED_HEIGHT: f32 = 88.0;
const EXPANDED_HEIGHT: f32 = 520.0;

const SEARCH_WIDTH: f32 = 526.0;
const SEARCH_HEIGHT: f32 = 64.0;
const BUTTON_SIZE: f32 = 60.0;
const BUTTON_GAP: f32 = 12.0;

const TOTAL_WIDTH: f32 = SEARCH_WIDTH + 4.0 * (BUTTON_SIZE + BUTTON_GAP);

const OPEN_SPRING: f32 = 25.0;
const CLOSE_SPRING: f32 = 32.0;
const EXPAND_SPRING: f32 = 24.0;
const COLLAPSE_SPRING: f32 = 29.0;
const HOVER_SPRING: f32 = 28.0;
const PRESS_SPRING: f32 = 38.0;

const SEARCH_TEXT: Color32 = Color32::from_rgb(65, 52, 44);
const SEARCH_HINT: Color32 = Color32::from_rgb(92, 76, 65);
const ICON_COLOR: Color32 = Color32::from_rgb(100, 87, 78);
const RESULTS_TEXT: Color32 = Color32::from_rgb(235, 235, 238);
const MUTED_TEXT: Color32 = Color32::from_rgb(165, 165, 175);

fn smoothstep(value: f32) -> f32 {
    let t = value.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn remap(value: f32, start: f32, end: f32) -> f32 {
    ((value - start) / (end - start)).clamp(0.0, 1.0)
}

struct Spring {
    value: f32,
    velocity: f32,
    target: f32,
}

impl Spring {
    fn new(value: f32) -> Self {
        Self {
            value,
            velocity: 0.0,
            target: value,
        }
    }

    fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    fn update(&mut self, dt: f32, frequency: f32) {
        if !self.is_active() {
            self.value = self.target;
            self.velocity = 0.0;
            return;
        }

        let displacement = self.value - self.target;
        let decay = (-frequency * dt).exp();

        let combined = self.velocity + frequency * displacement;

        self.value = self.target + (displacement + combined * dt) * decay;

        self.velocity = (self.velocity - frequency * combined * dt) * decay;

        if (self.value - self.target).abs() < 0.0005 && self.velocity.abs() < 0.005 {
            self.value = self.target;
            self.velocity = 0.0;
        }
    }

    fn is_active(&self) -> bool {
        (self.value - self.target).abs() > 0.0005 || self.velocity.abs() > 0.005
    }

    fn progress(&self) -> f32 {
        self.value.clamp(0.0, 1.0)
    }
}

struct ButtonMotion {
    hover: Spring,
    press: Spring,
}

impl ButtonMotion {
    fn new() -> Self {
        Self {
            hover: Spring::new(0.0),
            press: Spring::new(0.0),
        }
    }

    fn is_active(&self) -> bool {
        self.hover.is_active() || self.press.is_active()
    }
}

pub struct WindowConfig {
    pub width: u32,
    pub collapsed_height: u32,
    pub expanded_height: u32,
    pub corner_radius: f32,
    pub opacity: f32,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            width: WIDTH as u32,
            collapsed_height: COLLAPSED_HEIGHT as u32,
            expanded_height: EXPANDED_HEIGHT as u32,
            corner_radius: 32.0,
            opacity: 0.85,
        }
    }
}

pub struct LucentUI {
    pub state: AppState,
    pub config: WindowConfig,

    first_frame: bool,
    positioned_once: bool,
    closing: bool,
    native_expanded: bool,

    visibility: Spring,
    expansion: Spring,

    buttons: [ButtonMotion; 4],

    last_frame: Instant,
    delta_time: f32,
}

impl Default for LucentUI {
    fn default() -> Self {
        let mut state = AppState::new();
        state.show();

        Self {
            state,
            config: WindowConfig::default(),

            first_frame: true,
            positioned_once: false,
            closing: false,
            native_expanded: false,

            visibility: Spring::new(0.0),
            expansion: Spring::new(0.0),

            buttons: std::array::from_fn(|_| ButtonMotion::new()),

            last_frame: Instant::now(),
            delta_time: 0.0,
        }
    }
}

impl LucentUI {
    pub fn new() -> Self {
        Self::default()
    }

    fn placeholder(&self) -> &'static str {
        match self.state.category {
            SearchCategory::All => "Search",
            SearchCategory::Applications => "Search Applications",
            SearchCategory::Files => "Search Files",
            SearchCategory::Actions => "Search Actions",
            SearchCategory::Clipboard => "Search Clipboard",
        }
    }

    fn wants_expanded(&self) -> bool {
        !self.state.query.trim().is_empty() || self.state.category != SearchCategory::All
    }

    fn draw_search_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
        painter.circle_stroke(center + vec2(-2.0, -2.0), 9.0, Stroke::new(2.2_f32, color));

        painter.line_segment(
            [center + vec2(4.5, 4.5), center + vec2(11.0, 11.0)],
            Stroke::new(2.2_f32, color),
        );
    }

    fn draw_apps_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
        let stroke = Stroke::new(2.2_f32, color);

        painter.line_segment(
            [center + vec2(-10.0, 10.0), center + vec2(3.0, -13.0)],
            stroke,
        );

        painter.line_segment(
            [center + vec2(-3.0, -13.0), center + vec2(10.0, 10.0)],
            stroke,
        );

        painter.line_segment(
            [center + vec2(-12.0, 4.0), center + vec2(12.0, 4.0)],
            stroke,
        );
    }

    fn draw_folder_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
        let stroke = Stroke::new(2.0_f32, color);

        painter.add(egui::Shape::line(
            vec![
                center + vec2(-13.0, -9.0),
                center + vec2(-5.0, -9.0),
                center + vec2(-2.0, -6.0),
                center + vec2(13.0, -6.0),
                center + vec2(13.0, 10.0),
                center + vec2(-13.0, 10.0),
                center + vec2(-13.0, -9.0),
            ],
            stroke,
        ));

        painter.line_segment(
            [center + vec2(-13.0, -2.0), center + vec2(13.0, -2.0)],
            stroke,
        );
    }

    fn draw_layers_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
        let stroke = Stroke::new(2.0_f32, color);

        painter.add(egui::Shape::line(
            vec![
                center + vec2(0.0, -12.0),
                center + vec2(12.0, -4.0),
                center + vec2(0.0, 4.0),
                center + vec2(-12.0, -4.0),
                center + vec2(0.0, -12.0),
            ],
            stroke,
        ));

        painter.add(egui::Shape::line(
            vec![
                center + vec2(-7.0, 0.0),
                center + vec2(-12.0, 4.0),
                center + vec2(0.0, 12.0),
                center + vec2(12.0, 4.0),
                center + vec2(7.0, 0.0),
            ],
            stroke,
        ));
    }

    fn draw_clipboard_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
        let stroke = Stroke::new(2.0_f32, color);

        painter.rect_stroke(
            Rect::from_center_size(center + vec2(4.0, -4.0), vec2(17.0, 23.0)),
            CornerRadius::same(3),
            stroke,
            StrokeKind::Inside,
        );

        painter.rect_stroke(
            Rect::from_center_size(center + vec2(-4.0, 4.0), vec2(17.0, 23.0)),
            CornerRadius::same(3),
            stroke,
            StrokeKind::Inside,
        );
    }

    fn draw_category_icon(
        painter: &egui::Painter,
        center: Pos2,
        category: SearchCategory,
        color: Color32,
    ) {
        match category {
            SearchCategory::Applications => {
                Self::draw_apps_icon(painter, center, color);
            }

            SearchCategory::Files => {
                Self::draw_folder_icon(painter, center, color);
            }

            SearchCategory::Actions => {
                Self::draw_layers_icon(painter, center, color);
            }

            SearchCategory::Clipboard => {
                Self::draw_clipboard_icon(painter, center, color);
            }

            SearchCategory::All => {
                Self::draw_search_icon(painter, center, color);
            }
        }
    }

    fn draw_glass(painter: &egui::Painter, rect: Rect, radius: u8, alpha: u8) {
        painter.rect_filled(
            rect.translate(vec2(0.0, 2.0)),
            CornerRadius::same(radius),
            Color32::from_black_alpha(18),
        );

        painter.rect_filled(
            rect,
            CornerRadius::same(radius),
            Color32::from_rgba_unmultiplied(248, 235, 224, alpha),
        );

        painter.rect_stroke(
            rect,
            CornerRadius::same(radius),
            Stroke::new(1.2_f32, Color32::from_white_alpha(115)),
            StrokeKind::Inside,
        );

        painter.rect_stroke(
            rect.shrink(1.5),
            CornerRadius::same(radius.saturating_sub(1)),
            Stroke::new(0.5_f32, Color32::from_white_alpha(45)),
            StrokeKind::Inside,
        );
    }

    fn category_button(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        category: SearchCategory,
        tooltip: &str,
        index: usize,
    ) -> bool {
        let response = ui.interact(
            rect,
            Id::new(format!("category-{category:?}")),
            Sense::click(),
        );

        let selected = self.state.category == category;

        let hover_target = if selected {
            1.0
        } else if response.hovered() {
            0.8
        } else {
            0.0
        };

        let press_target = if response.is_pointer_button_down_on() {
            1.0
        } else {
            0.0
        };

        let motion = &mut self.buttons[index];

        motion.hover.set_target(hover_target);
        motion.press.set_target(press_target);

        motion.hover.update(self.delta_time, HOVER_SPRING);

        motion.press.update(self.delta_time, PRESS_SPRING);

        let hover = motion.hover.progress();
        let press = motion.press.progress();

        let scale = 1.0 + 0.055 * hover - 0.09 * press;

        let animated_rect = Rect::from_center_size(rect.center(), rect.size() * scale);

        let alpha = (215.0 + hover * 40.0) as u8;

        Self::draw_glass(
            ui.painter(),
            animated_rect,
            (animated_rect.height() / 2.0).round() as u8,
            alpha,
        );

        Self::draw_category_icon(ui.painter(), animated_rect.center(), category, ICON_COLOR);

        let clicked = response.clicked();

        response.on_hover_text(tooltip);

        if clicked && !self.closing {
            if selected {
                self.state.set_category(SearchCategory::All);
            } else {
                self.state.set_category(category);
            }

            return true;
        }

        false
    }

    fn draw_header(&mut self, ui: &mut egui::Ui, bounds: Rect) {
        let visibility = self.visibility.progress();

        let translation = 9.0 * (1.0 - visibility);

        let center_y = bounds.top() + COLLAPSED_HEIGHT / 2.0 + translation;

        let start_x = bounds.center().x - TOTAL_WIDTH / 2.0;

        let search_rect = Rect::from_min_size(
            Pos2::new(start_x, center_y - SEARCH_HEIGHT / 2.0),
            vec2(SEARCH_WIDTH, SEARCH_HEIGHT),
        );

        Self::draw_glass(ui.painter(), search_rect, 32, 225);

        Self::draw_search_icon(
            ui.painter(),
            Pos2::new(search_rect.left() + 32.0, search_rect.center().y),
            ICON_COLOR,
        );

        let edit_rect = Rect::from_min_max(
            Pos2::new(search_rect.left() + 60.0, search_rect.top() + 8.0),
            Pos2::new(search_rect.right() - 22.0, search_rect.bottom() - 8.0),
        );

        let placeholder = self.placeholder();

        let response = ui.put(
            edit_rect,
            egui::TextEdit::singleline(&mut self.state.query)
                .id(Id::new("lucent-search"))
                .frame(false)
                .desired_width(edit_rect.width())
                .margin(vec2(0.0, 0.0))
                .font(FontId::proportional(26.0))
                .text_color(SEARCH_TEXT)
                .horizontal_align(Align::Min)
                .vertical_align(Align::Center)
                .interactive(!self.closing),
        );

        if self.state.query.is_empty() {
            ui.painter().text(
                Pos2::new(edit_rect.left(), search_rect.center().y),
                Align2::LEFT_CENTER,
                placeholder,
                FontId::proportional(26.0),
                SEARCH_HINT,
            );
        }

        if self.first_frame {
            response.request_focus();
            self.first_frame = false;
        }

        if response.changed() {
            self.state.selected_index = 0;
        }

        let categories = [
            (SearchCategory::Applications, "Applications"),
            (SearchCategory::Files, "Files"),
            (SearchCategory::Actions, "Actions"),
            (SearchCategory::Clipboard, "Clipboard"),
        ];

        let mut x = search_rect.right() + BUTTON_GAP;

        for (index, (category, tooltip)) in categories.iter().enumerate() {
            let rect = Rect::from_min_size(
                Pos2::new(x, center_y - BUTTON_SIZE / 2.0),
                vec2(BUTTON_SIZE, BUTTON_SIZE),
            );

            if self.category_button(ui, rect, *category, tooltip, index) {
                response.request_focus();
            }

            x += BUTTON_SIZE + BUTTON_GAP;
        }
    }

    fn draw_results(&self, ui: &mut egui::Ui, bounds: Rect) {
        let progress = self.expansion.progress();

        if progress <= 0.001 {
            return;
        }

        let start_x = bounds.center().x - TOTAL_WIDTH / 2.0;

        let panel_top = bounds.top() + COLLAPSED_HEIGHT + 4.0;

        let full_height = EXPANDED_HEIGHT - COLLAPSED_HEIGHT - 16.0;

        let animated_height = full_height * progress;

        let panel = Rect::from_min_size(
            Pos2::new(start_x, panel_top),
            vec2(TOTAL_WIDTH, animated_height),
        );

        let panel = panel.intersect(bounds);

        if panel.height() < 2.0 {
            return;
        }

        let radius = (panel.height() / 2.0).min(28.0).round() as u8;

        let panel_opacity = smoothstep(remap(progress, 0.0, 0.45));

        let painter = ui.painter().with_clip_rect(panel.intersect(bounds));

        painter.rect_filled(
            panel,
            CornerRadius::same(radius),
            Color32::from_rgba_unmultiplied(28, 29, 33, (235.0 * panel_opacity) as u8),
        );

        painter.rect_stroke(
            panel,
            CornerRadius::same(radius),
            Stroke::new(
                1.0_f32,
                Color32::from_white_alpha((40.0 * panel_opacity) as u8),
            ),
            StrokeKind::Inside,
        );

        let heading_alpha = smoothstep(remap(progress, 0.08, 0.48));

        let results_alpha = smoothstep(remap(progress, 0.25, 0.80));

        let preview_alpha = smoothstep(remap(progress, 0.35, 0.90));

        let split = panel.left() + TOTAL_WIDTH * 0.52;

        if panel.height() > 45.0 {
            painter.line_segment(
                [
                    Pos2::new(split, panel.top() + 20.0),
                    Pos2::new(split, panel.bottom() - 20.0),
                ],
                Stroke::new(
                    1.0_f32,
                    Color32::from_white_alpha((25.0 * heading_alpha) as u8),
                ),
            );
        }

        painter.text(
            Pos2::new(
                panel.left() + 24.0,
                panel.top() + 24.0 + 6.0 * (1.0 - heading_alpha),
            ),
            Align2::LEFT_CENTER,
            "Search Results",
            FontId::proportional(15.0),
            MUTED_TEXT.gamma_multiply(heading_alpha),
        );

        let full_center_y = panel_top + full_height / 2.0;

        let left_center = Pos2::new(
            (panel.left() + split) / 2.0,
            full_center_y + 12.0 * (1.0 - results_alpha),
        );

        let right_center = Pos2::new(
            (split + panel.right()) / 2.0,
            full_center_y + 12.0 * (1.0 - preview_alpha),
        );

        let message = if self.state.query.trim().is_empty() {
            "Start typing to search"
        } else {
            "Search engine coming soon"
        };

        painter.text(
            left_center,
            Align2::CENTER_CENTER,
            message,
            FontId::proportional(17.0),
            RESULTS_TEXT.gamma_multiply(results_alpha),
        );

        Self::draw_search_icon(
            &painter,
            right_center - vec2(0.0, 24.0),
            MUTED_TEXT.gamma_multiply(preview_alpha),
        );

        painter.text(
            right_center + vec2(0.0, 16.0),
            Align2::CENTER_CENTER,
            "No item selected",
            FontId::proportional(17.0),
            RESULTS_TEXT.gamma_multiply(preview_alpha),
        );

        painter.text(
            right_center + vec2(0.0, 40.0),
            Align2::CENTER_CENTER,
            "Preview will appear here",
            FontId::proportional(13.0),
            MUTED_TEXT.gamma_multiply(preview_alpha),
        );
    }

    fn update_position(&mut self, ctx: &egui::Context) {
        if self.positioned_once {
            return;
        }

        let monitor_size = ctx.input(|i| i.viewport().monitor_size);

        if let Some(size) = monitor_size {
            let x = ((size.x - WIDTH) / 2.0).max(0.0);

            let y = ((size.y - EXPANDED_HEIGHT) / 2.0).max(0.0);

            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(Pos2::new(x, y)));

            self.positioned_once = true;
        }
    }

    fn update_window(&mut self, ctx: &egui::Context, available_height: f32) {
        let should_expand = self.wants_expanded() && !self.closing;

        if should_expand && !self.native_expanded {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(
                WIDTH,
                EXPANDED_HEIGHT,
            )));

            self.native_expanded = true;
        }

        let window_ready = available_height >= EXPANDED_HEIGHT - 4.0;

        if should_expand {
            if window_ready {
                self.expansion.set_target(1.0);
            }

            if !window_ready {
                ctx.request_repaint();
            }
        } else {
            self.expansion.set_target(0.0);
        }

        let frequency = if should_expand {
            EXPAND_SPRING
        } else {
            COLLAPSE_SPRING
        };

        self.expansion.update(self.delta_time, frequency);

        if !should_expand
            && self.native_expanded
            && self.expansion.progress() <= 0.001
            && !self.expansion.is_active()
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(
                WIDTH,
                COLLAPSED_HEIGHT,
            )));

            self.native_expanded = false;
        }
    }

    fn start_closing(&mut self) {
        if self.closing {
            return;
        }

        self.closing = true;

        self.visibility.set_target(0.0);
        self.expansion.set_target(0.0);
    }

    fn animations_active(&self) -> bool {
        self.visibility.is_active()
            || self.expansion.is_active()
            || self.buttons.iter().any(ButtonMotion::is_active)
    }
}

impl eframe::App for LucentUI {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let now = Instant::now();

        self.delta_time = now.duration_since(self.last_frame).as_secs_f32().min(0.05);

        self.last_frame = now;

        if self.first_frame {
            self.delta_time = 0.0;
            self.visibility.set_target(1.0);
        }

        self.update_position(ctx);

        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.start_closing();
        }

        let frequency = if self.closing {
            CLOSE_SPRING
        } else {
            OPEN_SPRING
        };

        self.visibility.update(self.delta_time, frequency);

        if self.closing && self.visibility.progress() <= 0.001 && !self.visibility.is_active() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);

            return;
        }

        let available_height = ctx.input(|i| i.viewport_rect().height());

        self.update_window(ctx, available_height);

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(Color32::TRANSPARENT))
            .show(ctx, |ui| {
                ui.set_opacity(self.visibility.progress());

                let bounds = ui.max_rect();

                self.draw_header(ui, bounds);
                self.draw_results(ui, bounds);
            });

        if self.animations_active() {
            ctx.request_repaint();
        }

        if self.wants_expanded() != self.native_expanded && !self.closing {
            ctx.request_repaint();
        }
    }
}

pub fn run() -> Result<(), String> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Lucent")
            .with_inner_size([WIDTH, COLLAPSED_HEIGHT])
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
            cc.egui_ctx.set_visuals(egui::Visuals::dark());

            Ok(Box::new(LucentUI::new()))
        }),
    )
    .map_err(|error| error.to_string())
}
