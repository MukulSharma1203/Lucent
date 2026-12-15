mod blur;
mod liquid;
mod motion;
mod theme;

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Id, Pos2, Rect, Sense, Stroke, StrokeKind,
    pos2, vec2,
};

use lucent_core::{AppState, SearchCategory};

use blur::NativeBlur;
use liquid::{LiquidShape, LiquidSurface};
use motion::{Spring, mix, segment};
use theme::{Palette, load_palette};

use std::time::Instant;

const WIDTH: f32 = 850.0;
const COLLAPSED_HEIGHT: f32 = 88.0;
const EXPANDED_HEIGHT: f32 = 520.0;

const MARGIN: f32 = 18.0;
const FULL_WIDTH: f32 = 814.0;

const SEARCH_HEIGHT: f32 = 64.0;
const SEARCH_WIDTH: f32 = 526.0;

const BUTTON_SIZE: f32 = 60.0;
const BUTTON_GAP: f32 = 12.0;

const FROSTED_LIGHT_ALPHA: u8 = 155;
const FROSTED_DARK_ALPHA: u8 = 175;
const FALLBACK_ALPHA: u8 = 235;

const CATEGORIES: [(SearchCategory, &str); 4] = [
    (SearchCategory::Applications, "Applications"),
    (SearchCategory::Files, "Files"),
    (SearchCategory::Actions, "Actions"),
    (SearchCategory::Clipboard, "Clipboard"),
];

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
            opacity: 0.92,
        }
    }
}

pub struct LucentUI {
    pub state: AppState,
    pub config: WindowConfig,

    visibility: Spring,
    morph: Spring,
    expansion: Spring,

    hover: [Spring; 4],

    preview_category: Option<SearchCategory>,

    native_expanded: bool,
    closing: bool,
    first_frame: bool,
    positioned: bool,

    palette: Palette,

    blur: Option<NativeBlur>,
    blur_initialized: bool,
    blur_supported: bool,

    previous_surface: Option<LiquidSurface>,
    previous_bounds: Option<Rect>,

    last_frame: Instant,
    dt: f32,
}

impl Default for LucentUI {
    fn default() -> Self {
        let mut state = AppState::new();
        state.show();

        Self {
            state,
            config: WindowConfig::default(),

            visibility: Spring::new(0.0),
            morph: Spring::new(0.0),
            expansion: Spring::new(0.0),

            hover: std::array::from_fn(|_| Spring::new(0.0)),

            preview_category: None,

            native_expanded: false,
            closing: false,
            first_frame: true,
            positioned: false,

            palette: load_palette(),

            blur: None,
            blur_initialized: false,
            blur_supported: false,

            previous_surface: None,
            previous_bounds: None,

            last_frame: Instant::now(),
            dt: 0.0,
        }
    }
}

impl LucentUI {
    pub fn new() -> Self {
        Self::default()
    }

    fn primary(&self) -> Color32 {
        self.palette.primary
    }

    fn secondary(&self) -> Color32 {
        self.palette.secondary
    }

    fn surface_alpha(&self) -> u8 {
        if !self.blur_supported {
            FALLBACK_ALPHA
        } else if self.palette.dark {
            FROSTED_DARK_ALPHA
        } else {
            FROSTED_LIGHT_ALPHA
        }
    }

    fn surface_color(&self) -> Color32 {
        self.palette.fill(self.surface_alpha())
    }

    fn initialize_blur(&mut self, frame: &eframe::Frame) {
        if self.blur_initialized {
            return;
        }

        self.blur_initialized = true;

        if std::env::var("LUCENT_BLUR").as_deref() == Ok("0") {
            return;
        }

        self.blur = NativeBlur::new(frame);

        self.blur_supported = self
            .blur
            .as_ref()
            .map(NativeBlur::supported)
            .unwrap_or(false);
    }

    fn update_blur(&mut self, surface: &LiquidSurface, bounds: Rect) {
        if !self.blur_supported {
            return;
        }

        if self.visibility.progress() < 0.08 {
            if let Some(blur) = &mut self.blur {
                blur.update(&[]);
            }

            self.previous_surface = None;
            self.previous_bounds = None;

            return;
        }

        if self.previous_surface.as_ref() == Some(surface) && self.previous_bounds == Some(bounds) {
            return;
        }

        let rectangles = surface.blur_region(bounds);

        if let Some(blur) = &mut self.blur {
            blur.update(&rectangles);
        }

        self.previous_surface = Some(surface.clone());
        self.previous_bounds = Some(bounds);
    }

    fn placeholder(&self) -> &'static str {
        let category = self.preview_category.unwrap_or(self.state.category);

        match category {
            SearchCategory::All => "Search",
            SearchCategory::Applications => "Applications",
            SearchCategory::Files => "Files",
            SearchCategory::Actions => "Actions",
            SearchCategory::Clipboard => "Clipboard",
        }
    }

    fn wants_expanded(&self) -> bool {
        !self.state.query.trim().is_empty() || self.state.category != SearchCategory::All
    }

    fn paint_icon(
        painter: &egui::Painter,
        center: Pos2,
        category: SearchCategory,
        color: Color32,
        scale: f32,
    ) {
        let p = |x: f32, y: f32| center + vec2(x, y) * scale;

        let stroke = Stroke::new(2.0_f32 * scale, color);

        match category {
            SearchCategory::All => {
                painter.circle_stroke(p(-2.0, -2.0), 9.0 * scale, stroke);

                painter.line_segment([p(4.5, 4.5), p(11.0, 11.0)], stroke);
            }

            SearchCategory::Applications => {
                painter.line_segment([p(-10.0, 10.0), p(3.0, -13.0)], stroke);

                painter.line_segment([p(-3.0, -13.0), p(10.0, 10.0)], stroke);

                painter.line_segment([p(-12.0, 4.0), p(12.0, 4.0)], stroke);
            }

            SearchCategory::Files => {
                painter.add(egui::Shape::line(
                    vec![
                        p(-13.0, -9.0),
                        p(-5.0, -9.0),
                        p(-2.0, -6.0),
                        p(13.0, -6.0),
                        p(13.0, 10.0),
                        p(-13.0, 10.0),
                        p(-13.0, -9.0),
                    ],
                    stroke,
                ));

                painter.line_segment([p(-13.0, -2.0), p(13.0, -2.0)], stroke);
            }

            SearchCategory::Actions => {
                painter.add(egui::Shape::line(
                    vec![
                        p(0.0, -12.0),
                        p(12.0, -4.0),
                        p(0.0, 4.0),
                        p(-12.0, -4.0),
                        p(0.0, -12.0),
                    ],
                    stroke,
                ));

                painter.add(egui::Shape::line(
                    vec![
                        p(-7.0, 0.0),
                        p(-12.0, 4.0),
                        p(0.0, 12.0),
                        p(12.0, 4.0),
                        p(7.0, 0.0),
                    ],
                    stroke,
                ));
            }

            SearchCategory::Clipboard => {
                painter.rect_stroke(
                    Rect::from_center_size(p(4.0, -4.0), vec2(17.0, 23.0) * scale),
                    CornerRadius::same(3),
                    stroke,
                    StrokeKind::Inside,
                );

                painter.rect_stroke(
                    Rect::from_center_size(p(-4.0, 4.0), vec2(17.0, 23.0) * scale),
                    CornerRadius::same(3),
                    stroke,
                    StrokeKind::Inside,
                );
            }
        }
    }

    fn draw_static_surface(&self, painter: &egui::Painter, rect: Rect, radius: u8) {
        painter.rect_filled(rect, CornerRadius::same(radius), self.surface_color());

        painter.rect_stroke(
            rect,
            CornerRadius::same(radius),
            Stroke::new(0.8_f32, self.palette.border),
            StrokeKind::Inside,
        );
    }

    fn header_top(&self) -> f32 {
        12.0 + 7.0 * (1.0 - self.visibility.progress())
    }

    fn button_geometry(
        &self,
        index: usize,
        reveal: f32,
        absorb: f32,
        top: f32,
    ) -> (Pos2, f32, f32) {
        let delay = index as f32 * 0.035;

        let emerge = segment(reveal, delay, 0.93 + delay * 0.5);

        let final_x = MARGIN
            + SEARCH_WIDTH
            + BUTTON_GAP
            + BUTTON_SIZE * 0.5
            + index as f32 * (BUTTON_SIZE + BUTTON_GAP);

        let initial_x = MARGIN + FULL_WIDTH - 38.0;

        let x = mix(initial_x, final_x, emerge);

        let radius = mix(13.0, BUTTON_SIZE * 0.5, emerge);

        let absorb_delay = index as f32 * 0.045;

        let absorption = segment(absorb, absorb_delay, 0.65 + absorb_delay);

        let absorbed_x = mix(x, MARGIN + FULL_WIDTH - 35.0, absorption);

        let center = pos2(absorbed_x, top + SEARCH_HEIGHT * 0.5);

        let hover = self.hover[index].progress();

        let radius = radius * (1.0 + hover * 0.035);

        let opacity = segment(reveal, 0.43 + delay, 0.88 + delay) * (1.0 - absorption);

        (center, radius, opacity)
    }

    fn update_window(&mut self, ctx: &egui::Context) {
        let expand = self.wants_expanded() && !self.closing;

        if expand && !self.native_expanded {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(
                WIDTH,
                EXPANDED_HEIGHT,
            )));

            self.native_expanded = true;
        }

        let ready = ctx.input(|i| i.viewport_rect().height() >= EXPANDED_HEIGHT - 4.0);

        if expand && ready {
            self.expansion.set_target(1.0);
        } else if !expand {
            self.expansion.set_target(0.0);
        }

        self.expansion
            .update(self.dt, if expand { 20.0 } else { 25.0 });

        if expand && !ready {
            ctx.request_repaint();
        }

        if !expand && self.native_expanded && !self.expansion.active() {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(
                WIDTH,
                COLLAPSED_HEIGHT,
            )));

            self.native_expanded = false;
        }
    }

    fn update_position(&mut self, ctx: &egui::Context) {
        if self.positioned {
            return;
        }

        if let Some(size) = ctx.input(|i| i.viewport().monitor_size) {
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos2(
                ((size.x - WIDTH) / 2.0).max(0.0),
                ((size.y - EXPANDED_HEIGHT) / 2.0).max(0.0),
            )));

            self.positioned = true;
        }
    }

    fn draw_surface(&mut self, ui: &egui::Ui) {
        let top = self.header_top();

        let reveal = self.morph.progress();
        let expand = self.expansion.progress();

        let absorb = segment(expand, 0.0, 0.48);

        let contraction = segment(reveal, 0.02, 0.68);

        let width = mix(
            mix(FULL_WIDTH, SEARCH_WIDTH, contraction),
            FULL_WIDTH,
            absorb,
        );

        let grow = segment(expand, 0.15, 1.0);

        let height = mix(SEARCH_HEIGHT, EXPANDED_HEIGHT - 24.0, grow);

        let rect = Rect::from_min_size(pos2(MARGIN, top), vec2(width, height));

        let radius = mix(32.0, 25.0, grow);

        let settled = !self.morph.active()
            && !self.expansion.active()
            && !self.hover.iter().any(Spring::active);

        let blending = if settled {
            0.0
        } else {
            mix(32.0, 8.0, segment(reveal, 0.5, 1.0))
        };

        let mut surface = LiquidSurface::new(blending);

        surface.add(LiquidShape::RoundedRect {
            rect,
            radius: if settled { radius.round() } else { radius },
        });

        let show_circles = if settled {
            reveal > 0.99 && expand < 0.01
        } else {
            reveal > 0.015 && absorb < 0.985
        };

        if show_circles {
            for index in 0..4 {
                let (center, r, _) = self.button_geometry(index, reveal, absorb, top);

                surface.add(LiquidShape::Circle { center, radius: r });
            }
        }

        let paint_height = (top + height + 6.0).max(COLLAPSED_HEIGHT);

        let bounds =
            Rect::from_min_max(pos2(0.0, 0.0), pos2(WIDTH, paint_height)).intersect(ui.max_rect());

        if settled {
            self.draw_static_surface(ui.painter(), rect, radius.round() as u8);

            if show_circles {
                for index in 0..4 {
                    let (center, r, _) = self.button_geometry(index, reveal, absorb, top);

                    self.draw_static_surface(
                        ui.painter(),
                        Rect::from_center_size(center, vec2(r * 2.0, r * 2.0)),
                        r.round() as u8,
                    );
                }
            }
        } else {
            surface.paint(
                ui.painter(),
                bounds,
                ui.ctx().pixels_per_point(),
                &self.palette,
                self.surface_alpha(),
            );
        }

        self.update_blur(&surface, bounds);
    }

    fn draw_header(&mut self, ui: &mut egui::Ui) {
        let top = self.header_top();
        let reveal = self.morph.progress();
        let expand = self.expansion.progress();

        let absorb = segment(expand, 0.0, 0.48);

        let contraction = segment(reveal, 0.02, 0.68);

        let width = mix(
            mix(FULL_WIDTH, SEARCH_WIDTH, contraction),
            FULL_WIDTH,
            absorb,
        );

        let center_y = top + SEARCH_HEIGHT / 2.0;

        let primary = self.primary();
        let secondary = self.secondary();

        Self::paint_icon(
            ui.painter(),
            pos2(MARGIN + 32.0, center_y),
            self.state.category,
            secondary,
            1.0,
        );

        let edit_rect = Rect::from_min_size(
            pos2(MARGIN + 60.0, top + 8.0),
            vec2((width - 88.0).max(50.0), SEARCH_HEIGHT - 16.0),
        );

        let placeholder = self.placeholder();

        let response = ui.put(
            edit_rect,
            egui::TextEdit::singleline(&mut self.state.query)
                .id(Id::new("lucent-search"))
                .frame(false)
                .margin(vec2(0.0, 0.0))
                .desired_width(edit_rect.width())
                .font(FontId::proportional(26.0))
                .horizontal_align(Align::Min)
                .vertical_align(Align::Center)
                .text_color(primary)
                .interactive(!self.closing),
        );

        if self.state.query.is_empty() {
            ui.painter().text(
                pos2(edit_rect.left(), center_y),
                Align2::LEFT_CENTER,
                placeholder,
                FontId::proportional(26.0),
                secondary,
            );
        }

        if self.first_frame {
            response.request_focus();
            self.first_frame = false;
        }

        if response.changed() {
            self.state.selected_index = 0;
            ui.ctx().request_repaint();
        }

        self.preview_category = None;

        for (index, (category, _)) in CATEGORIES.iter().enumerate() {
            let (center, radius, opacity) = self.button_geometry(index, reveal, absorb, top);

            if opacity < 0.01 {
                self.hover[index].set_target(0.0);
                self.hover[index].update(self.dt, 30.0);
                continue;
            }

            let hitbox = Rect::from_center_size(center, vec2(radius * 2.0, radius * 2.0));

            let button = ui.interact(hitbox, Id::new(("category", index)), Sense::click());

            let hovered = button.hovered() && opacity > 0.5;

            self.hover[index].set_target(if hovered { 1.0 } else { 0.0 });

            self.hover[index].update(self.dt, 30.0);

            if hovered {
                self.preview_category = Some(*category);

                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }

            Self::paint_icon(
                ui.painter(),
                center,
                *category,
                secondary.gamma_multiply(opacity),
                mix(0.72, 1.0, opacity),
            );

            if button.clicked() && opacity > 0.5 && !self.closing {
                self.state.set_category(*category);
                response.request_focus();
                ui.ctx().request_repaint();
            }
        }
    }

    fn draw_results(&self, ui: &mut egui::Ui) {
        let progress = self.expansion.progress();

        if progress < 0.22 {
            return;
        }

        let alpha = segment(progress, 0.25, 0.86);

        let top = self.header_top() + SEARCH_HEIGHT;

        let animated_bottom = mix(top, EXPANDED_HEIGHT - 12.0, segment(progress, 0.15, 1.0));

        let clip = Rect::from_min_max(
            pos2(MARGIN + 8.0, top),
            pos2(MARGIN + FULL_WIDTH - 8.0, animated_bottom.max(top)),
        );

        let painter = ui.painter().with_clip_rect(clip);

        let primary = self.primary().gamma_multiply(alpha);

        let secondary = self.secondary().gamma_multiply(alpha);

        let split = MARGIN + FULL_WIDTH * 0.52;

        painter.line_segment(
            [
                pos2(MARGIN + 20.0, top),
                pos2(MARGIN + FULL_WIDTH - 20.0, top),
            ],
            Stroke::new(1.0_f32, secondary.gamma_multiply(0.23)),
        );

        painter.line_segment(
            [pos2(split, top + 18.0), pos2(split, EXPANDED_HEIGHT - 32.0)],
            Stroke::new(1.0_f32, secondary.gamma_multiply(0.23)),
        );

        painter.text(
            pos2(MARGIN + 24.0, top + 26.0),
            Align2::LEFT_CENTER,
            "Search Results",
            FontId::proportional(14.0),
            secondary,
        );

        let center_y = (top + EXPANDED_HEIGHT - 24.0) / 2.0 + 8.0 * (1.0 - alpha);

        let left_center = pos2((MARGIN + split) / 2.0, center_y);

        let right_center = pos2((split + MARGIN + FULL_WIDTH) / 2.0, center_y);

        painter.text(
            left_center,
            Align2::CENTER_CENTER,
            "Search engine coming soon",
            FontId::proportional(16.0),
            primary,
        );

        Self::paint_icon(
            &painter,
            right_center - vec2(0.0, 26.0),
            SearchCategory::All,
            secondary,
            1.15,
        );

        painter.text(
            right_center + vec2(0.0, 14.0),
            Align2::CENTER_CENTER,
            "No item selected",
            FontId::proportional(16.0),
            primary,
        );

        painter.text(
            right_center + vec2(0.0, 39.0),
            Align2::CENTER_CENTER,
            "Preview will appear here",
            FontId::proportional(12.0),
            secondary,
        );
    }

    fn update_morph(&mut self, ctx: &egui::Context) {
        let pointer = ctx.input(|i| i.pointer.hover_pos());

        let reveal_zone = Rect::from_min_max(pos2(480.0, 0.0), pos2(WIDTH, COLLAPSED_HEIGHT));

        let pointer_near_buttons = pointer.map(|p| reveal_zone.contains(p)).unwrap_or(false);

        let keep_visible = pointer_near_buttons
            || (self.morph.progress() > 0.01
                && pointer
                    .map(|p| p.x > 475.0 && p.y < COLLAPSED_HEIGHT)
                    .unwrap_or(false));

        let show_buttons = keep_visible && !self.wants_expanded() && !self.closing;

        self.morph.set_target(if show_buttons { 1.0 } else { 0.0 });

        self.morph
            .update(self.dt, if show_buttons { 15.0 } else { 20.0 });
    }
}

impl eframe::App for LucentUI {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.initialize_blur(frame);

        if self.first_frame {
            ctx.set_zoom_factor(1.0);

            ctx.set_visuals(if self.palette.dark {
                egui::Visuals::dark()
            } else {
                egui::Visuals::light()
            });

            self.last_frame = Instant::now();
        }

        let now = Instant::now();

        self.dt = now.duration_since(self.last_frame).as_secs_f32().min(0.05);

        self.last_frame = now;

        if self.first_frame {
            self.visibility.set_target(1.0);
        }

        self.update_position(ctx);

        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.closing = true;
            self.visibility.set_target(0.0);
        }

        self.visibility
            .update(self.dt, if self.closing { 32.0 } else { 25.0 });

        if self.closing && !self.visibility.active() {
            if let Some(blur) = &mut self.blur {
                blur.update(&[]);
            }

            ctx.send_viewport_cmd(egui::ViewportCommand::Close);

            return;
        }

        self.update_window(ctx);
        self.update_morph(ctx);

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(Color32::TRANSPARENT))
            .show(ctx, |ui| {
                ui.set_opacity(self.visibility.progress());

                self.draw_surface(ui);
                self.draw_header(ui);
                self.draw_results(ui);
            });

        if self.visibility.active()
            || self.expansion.active()
            || self.morph.active()
            || self.hover.iter().any(Spring::active)
            || (self.wants_expanded() != self.native_expanded && !self.closing)
        {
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
        Box::new(|_| Ok(Box::new(LucentUI::new()))),
    )
    .map_err(|error| error.to_string())
}
