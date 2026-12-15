use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Id, Rect, Sense, TextureHandle, TextureOptions,
    pos2, vec2,
};

use lucent_core::{
    AppState, SearchCategory,
    history::UsageHistory,
    search::{SearchEngine, SearchItem, SearchResult},
};

use lucent_platform::apps::{self, Application};

use crate::theme::Palette;

use std::{
    collections::HashMap,
    sync::mpsc::{self, Receiver},
};

const RESULT_LIMIT: usize = 100;
const ROW_HEIGHT: f32 = 52.0;
const VISIBLE_ROWS: usize = 7;

pub struct Results {
    applications: Vec<Application>,
    items: Vec<SearchItem>,
    matches: Vec<SearchResult>,

    engine: SearchEngine,
    history: UsageHistory,

    icons: HashMap<usize, Option<TextureHandle>>,

    receiver: Option<Receiver<Vec<Application>>>,

    last_query: String,
    last_category: SearchCategory,
    dirty: bool,
    loading: bool,

    scroll_offset: usize,
    error: Option<String>,
}

impl Results {
    pub fn new() -> Self {
        Self {
            applications: Vec::new(),
            items: Vec::new(),
            matches: Vec::new(),

            engine: SearchEngine::new(),
            history: UsageHistory::load(),

            icons: HashMap::new(),
            receiver: None,

            last_query: String::new(),
            last_category: SearchCategory::All,

            dirty: true,
            loading: true,

            scroll_offset: 0,
            error: None,
        }
    }

    pub fn initialize(&mut self, context: &egui::Context) {
        let (sender, receiver) = mpsc::channel();

        let context = context.clone();

        std::thread::spawn(move || {
            let applications = apps::discover();

            let _ = sender.send(applications);

            context.request_repaint();
        });

        self.receiver = Some(receiver);
    }

    pub fn refresh(&mut self, state: &mut AppState) {
        if let Some(receiver) = &self.receiver {
            match receiver.try_recv() {
                Ok(applications) => {
                    self.items = applications.iter().map(|app| app.item.clone()).collect();

                    self.applications = applications;
                    self.receiver = None;
                    self.loading = false;
                    self.dirty = true;
                }

                Err(mpsc::TryRecvError::Disconnected) => {
                    self.receiver = None;
                    self.loading = false;
                    self.error = Some("Application discovery failed".into());
                }

                Err(mpsc::TryRecvError::Empty) => {}
            }
        }

        if !self.dirty && self.last_query == state.query && self.last_category == state.category {
            return;
        }

        self.matches = self.engine.search(
            &self.items,
            &state.query,
            state.category,
            &self.history,
            RESULT_LIMIT,
        );

        self.last_query = state.query.clone();
        self.last_category = state.category;

        state.selected_index = 0;
        self.scroll_offset = 0;
        self.dirty = false;
        self.error = None;
    }

    fn ensure_visible(&mut self, index: usize) {
        if index < self.scroll_offset {
            self.scroll_offset = index;
        }

        if index >= self.scroll_offset + VISIBLE_ROWS {
            self.scroll_offset = index + 1 - VISIBLE_ROWS;
        }
    }

    pub fn keyboard(&mut self, context: &egui::Context, state: &mut AppState) -> bool {
        if self.matches.is_empty() {
            return false;
        }

        let down = context
            .input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown));

        let up =
            context.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp));

        if down {
            state.select_next(self.matches.len());
            self.ensure_visible(state.selected_index);
        }

        if up {
            state.select_previous(self.matches.len());
            self.ensure_visible(state.selected_index);
        }

        let enter =
            context.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Enter));

        if enter {
            return self.launch_selected(state);
        }

        false
    }

    fn launch_selected(&mut self, state: &AppState) -> bool {
        let Some(result) = self.matches.get(state.selected_index) else {
            return false;
        };

        let Some(app) = self.applications.get(result.index) else {
            return false;
        };

        match apps::launch(app) {
            Ok(()) => {
                self.history.record(&app.item.id);
                true
            }

            Err(error) => {
                self.error = Some(error);
                false
            }
        }
    }

    fn icon(&mut self, context: &egui::Context, index: usize) -> Option<TextureHandle> {
        if let Some(texture) = self.icons.get(&index) {
            return texture.clone();
        }

        let texture = self
            .applications
            .get(index)
            .and_then(|app| app.icon_path.as_deref())
            .and_then(|path| apps::load_icon(path, 128))
            .map(|icon| {
                let image =
                    egui::ColorImage::from_rgba_unmultiplied([icon.width, icon.height], &icon.rgba);

                context.load_texture(format!("lucent-app-{index}"), image, TextureOptions::LINEAR)
            });

        self.icons.insert(index, texture.clone());

        texture
    }

    fn paint_icon(
        &mut self,
        painter: &egui::Painter,
        context: &egui::Context,
        index: usize,
        rect: Rect,
        color: Color32,
        opacity: f32,
    ) {
        if let Some(texture) = self.icon(context, index) {
            let aspect = texture.size_vec2().x / texture.size_vec2().y.max(1.0);

            let size = if aspect >= 1.0 {
                vec2(rect.width(), rect.width() / aspect)
            } else {
                vec2(rect.height() * aspect, rect.height())
            };

            painter.image(
                texture.id(),
                Rect::from_center_size(rect.center(), size),
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE.gamma_multiply(opacity),
            );
        } else {
            painter.rect_filled(rect, CornerRadius::same(9), color.gamma_multiply(0.14));

            let title = &self.items[index].title;

            let initial = title
                .chars()
                .next()
                .unwrap_or('?')
                .to_uppercase()
                .to_string();

            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                initial,
                FontId::proportional(rect.height() * 0.48),
                color,
            );
        }
    }

    fn truncate(text: &str, length: usize) -> String {
        if text.chars().count() <= length {
            return text.to_string();
        }

        let mut result: String = text.chars().take(length - 1).collect();

        result.push('…');
        result
    }

    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        state: &mut AppState,
        palette: &Palette,
        panel: Rect,
        alpha: f32,
    ) -> bool {
        let split = panel.left() + panel.width() * 0.52;

        let painter = ui.painter().with_clip_rect(panel);

        let primary = palette.primary.gamma_multiply(alpha);

        let secondary = palette.secondary.gamma_multiply(alpha);

        painter.line_segment(
            [
                pos2(split, panel.top() + 16.0),
                pos2(split, panel.bottom() - 16.0),
            ],
            egui::Stroke::new(1.0_f32, secondary.gamma_multiply(0.23)),
        );

        let heading = match state.category {
            SearchCategory::Applications => "Applications",

            SearchCategory::Files => "Files",

            SearchCategory::Actions => "Actions",

            SearchCategory::Clipboard => "Clipboard",

            SearchCategory::All => "Search Results",
        };

        painter.text(
            pos2(panel.left() + 24.0, panel.top() + 22.0),
            Align2::LEFT_CENTER,
            heading,
            FontId::proportional(14.0),
            secondary,
        );

        let left_center = pos2((panel.left() + split) * 0.5, panel.center().y);

        if self.loading {
            painter.text(
                left_center,
                Align2::CENTER_CENTER,
                "Loading applications…",
                FontId::proportional(16.0),
                secondary,
            );

            return false;
        }

        if self.matches.is_empty() {
            let message = match state.category {
                SearchCategory::Files => "File search coming in Phase 9",

                SearchCategory::Actions => "System actions coming soon",

                SearchCategory::Clipboard => "Clipboard history coming soon",

                _ => "No results found",
            };

            painter.text(
                left_center,
                Align2::CENTER_CENTER,
                message,
                FontId::proportional(16.0),
                secondary,
            );

            return false;
        }

        painter.text(
            pos2(split - 20.0, panel.top() + 22.0),
            Align2::RIGHT_CENTER,
            format!("{}", self.matches.len()),
            FontId::proportional(12.0),
            secondary,
        );

        let list_top = panel.top() + 42.0;

        let list_rect = Rect::from_min_max(
            pos2(panel.left() + 10.0, list_top),
            pos2(split - 10.0, panel.bottom() - 24.0),
        );

        let pointer_inside = ui.ctx().input(|input| {
            input
                .pointer
                .hover_pos()
                .map(|p| list_rect.contains(p))
                .unwrap_or(false)
        });

        if pointer_inside && alpha > 0.8 {
            let scroll = ui.ctx().input(|input| input.smooth_scroll_delta.y);

            if scroll.abs() > 2.0 {
                let max = self.matches.len().saturating_sub(VISIBLE_ROWS);

                if scroll < 0.0 {
                    self.scroll_offset = (self.scroll_offset + 1).min(max);
                } else {
                    self.scroll_offset = self.scroll_offset.saturating_sub(1);
                }
            }
        }

        let end = (self.scroll_offset + VISIBLE_ROWS).min(self.matches.len());

        let mut launch = false;

        let list_painter = painter.with_clip_rect(list_rect);

        for position in self.scroll_offset..end {
            let index = self.matches[position].index;

            let row = Rect::from_min_size(
                pos2(
                    list_rect.left(),
                    list_top + (position - self.scroll_offset) as f32 * ROW_HEIGHT,
                ),
                vec2(list_rect.width(), ROW_HEIGHT - 4.0),
            );

            let response = ui.interact(
                row.intersect(list_rect),
                Id::new(("search-result", position)),
                Sense::click(),
            );

            let selected = state.selected_index == position;

            if selected {
                let color = if palette.dark {
                    Color32::from_rgba_unmultiplied(100, 150, 255, 65)
                } else {
                    Color32::from_rgba_unmultiplied(50, 100, 220, 35)
                };

                list_painter.rect_filled(row, CornerRadius::same(12), color.gamma_multiply(alpha));
            } else if response.hovered() {
                list_painter.rect_filled(row, CornerRadius::same(12), primary.gamma_multiply(0.07));
            }

            let icon_rect =
                Rect::from_center_size(pos2(row.left() + 27.0, row.center().y), vec2(35.0, 35.0));

            self.paint_icon(&list_painter, ui.ctx(), index, icon_rect, primary, alpha);

            let app = &self.applications[index];

            list_painter.text(
                pos2(row.left() + 55.0, row.center().y - 7.0),
                Align2::LEFT_CENTER,
                Self::truncate(&app.item.title, 35),
                FontId::proportional(16.0),
                primary,
            );

            let subtitle = if app.item.description.is_empty() {
                "Application"
            } else {
                &app.item.description
            };

            list_painter.text(
                pos2(row.left() + 55.0, row.center().y + 12.0),
                Align2::LEFT_CENTER,
                Self::truncate(subtitle, 46),
                FontId::proportional(11.0),
                secondary,
            );

            if alpha > 0.85 {
                if response.clicked() {
                    state.selected_index = position;

                    ui.ctx().memory_mut(|memory| {
                        memory.request_focus(Id::new("lucent-search"));
                    });
                }

                if response.double_clicked() {
                    state.selected_index = position;
                    launch = true;
                }
            }
        }

        let preview = Rect::from_min_max(
            pos2(split + 16.0, panel.top()),
            pos2(panel.right() - 16.0, panel.bottom()),
        );

        if let Some(result) = self.matches.get(state.selected_index) {
            let index = result.index;

            let center = pos2(preview.center().x, preview.top() + 105.0);

            self.paint_icon(
                &painter,
                ui.ctx(),
                index,
                Rect::from_center_size(center, vec2(100.0, 100.0)),
                primary,
                alpha,
            );

            let app = &self.applications[index];

            painter.text(
                pos2(center.x, center.y + 75.0),
                Align2::CENTER_CENTER,
                Self::truncate(&app.item.title, 30),
                FontId::proportional(23.0),
                primary,
            );

            painter.text(
                pos2(center.x, center.y + 103.0),
                Align2::CENTER_CENTER,
                "Application",
                FontId::proportional(13.0),
                secondary,
            );

            let description = Self::truncate(&app.item.description, 160);

            let galley = painter.layout(
                description,
                FontId::proportional(13.0),
                secondary,
                preview.width() - 24.0,
            );

            painter.galley(
                pos2(preview.center().x - galley.size().x / 2.0, center.y + 130.0),
                galley,
                secondary,
            );

            let button_rect = Rect::from_center_size(
                pos2(preview.center().x, preview.bottom() - 48.0),
                vec2(150.0, 34.0),
            );

            let button = ui.interact(
                button_rect.intersect(panel),
                Id::new("launch-application"),
                Sense::click(),
            );

            painter.rect_filled(
                button_rect,
                CornerRadius::same(17),
                primary.gamma_multiply(if button.hovered() { 0.15 } else { 0.08 }),
            );

            painter.text(
                button_rect.center(),
                Align2::CENTER_CENTER,
                "Open Application",
                FontId::proportional(13.0),
                primary,
            );

            if button.clicked() && alpha > 0.85 {
                launch = true;
            }
        }

        painter.text(
            pos2(panel.left() + 24.0, panel.bottom() - 14.0),
            Align2::LEFT_CENTER,
            "↑ ↓ Navigate     ↵ Open",
            FontId::proportional(11.0),
            secondary,
        );

        if let Some(error) = &self.error {
            painter.text(
                pos2(preview.center().x, preview.bottom() - 12.0),
                Align2::CENTER_CENTER,
                Self::truncate(error, 45),
                FontId::proportional(11.0),
                Color32::from_rgb(220, 85, 85),
            );
        }

        launch && self.launch_selected(state)
    }
}
