#[path = "file_preview.rs"]
mod file_preview;

#[path = "clipboard_view.rs"]
mod clipboard_view;

use clipboard_view::ClipboardView;

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Id, Rect, Sense, TextureHandle, TextureOptions,
    pos2, vec2,
};

use lucent_core::{
    AppState, SearchCategory,
    history::UsageHistory,
    quick::{self, QuickKind, QuickResult, SystemAction},
    search::{SearchEngine, SearchItem},
};

use lucent_platform::{
    actions,
    apps::{self, Application},
    files::{self, FileEntry},
};

use crate::theme::Palette;
use file_preview::{FilePreview, paint_file_icon};

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        Arc,
        mpsc::{self, Receiver},
    },
    time::{Duration, Instant},
};

const RESULT_LIMIT: usize = 100;
const ROW_HEIGHT: f32 = 52.0;
const VISIBLE_ROWS: usize = 7;

#[derive(Clone)]
#[allow(clippy::large_enum_variant)]
enum Target {
    Application(Arc<Application>),
    File(Arc<FileEntry>),
    Quick(QuickResult),
}

#[derive(Clone)]
struct Row {
    item: SearchItem,
    target: Target,
    score: u32,
}

#[derive(Default)]
struct Catalog {
    items: Vec<SearchItem>,
    targets: Vec<Target>,
}

impl Catalog {
    fn applications(applications: Vec<Application>) -> Self {
        let mut catalog = Self::default();

        for application in applications {
            catalog.items.push(application.item.clone());

            catalog
                .targets
                .push(Target::Application(Arc::new(application)));
        }

        catalog
    }

    fn files(entries: Vec<FileEntry>) -> Self {
        let mut catalog = Self::default();

        for entry in entries {
            catalog.items.push(entry.search_item());

            catalog.targets.push(Target::File(Arc::new(entry)));
        }

        catalog
    }
}

enum Discovery {
    Applications(Arc<Catalog>),
    Files(Arc<Catalog>),
    FilesFinished,
}

struct SearchResponse {
    revision: u64,
    rows: Vec<Row>,
}

pub struct Results {
    preferences: lucent_core::preferences::Preferences,
    applications: Arc<Catalog>,
    files: Arc<Catalog>,
    clipboard_view: ClipboardView,
    rows: Vec<Row>,

    history: UsageHistory,

    icons: HashMap<PathBuf, Option<TextureHandle>>,

    app_receiver: Option<Receiver<Discovery>>,

    file_receiver: Option<Receiver<Discovery>>,

    search_worker: Option<Receiver<SearchResponse>>,

    context: Option<egui::Context>,

    last_query: String,
    last_category: SearchCategory,

    revision: u64,
    dirty: bool,
    searching: bool,

    deadline: Instant,

    applications_loading: bool,
    files_loading: bool,
    files_started: bool,

    scroll_offset: usize,

    file_preview: FilePreview,

    confirmation: Option<String>,
    confirm_selected: bool,

    error: Option<String>,
    notice: Option<String>,
}

impl Results {
    fn search_debounce(&self) -> Duration {
        Duration::from_millis(self.preferences.search_delay)
    }

    pub fn new() -> Self {
        Self {
            preferences: lucent_core::preferences::Preferences::load(),
            applications: Arc::new(Catalog::default()),
            clipboard_view: ClipboardView::new(),
            files: Arc::new(Catalog::default()),

            rows: Vec::new(),

            history: UsageHistory::load(),

            icons: HashMap::new(),

            app_receiver: None,
            file_receiver: None,
            search_worker: None,

            context: None,

            last_query: String::new(),

            last_category: SearchCategory::All,

            revision: 0,
            dirty: true,
            searching: false,

            deadline: Instant::now(),

            applications_loading: true,
            files_loading: false,
            files_started: false,

            scroll_offset: 0,

            file_preview: FilePreview::new(),

            confirmation: None,
            confirm_selected: false,

            error: None,
            notice: None,
        }
    }

    pub fn initialize(&mut self, context: &egui::Context) {
        if self.context.is_some() {
            return;
        }

        self.context = Some(context.clone());

        let (sender, receiver) = mpsc::channel();

        self.app_receiver = Some(receiver);

        let context = context.clone();

        std::thread::spawn(move || {
            let applications = apps::discover();

            let catalog = Arc::new(Catalog::applications(applications));

            let _ = sender.send(Discovery::Applications(catalog));

            context.request_repaint();
        });
    }

    fn start_files(&mut self) {
        if self.files_started {
            return;
        }

        let Some(context) = self.context.clone() else {
            return;
        };

        self.files_started = true;
        self.files_loading = true;

        let (sender, receiver) = mpsc::channel();

        self.file_receiver = Some(receiver);

        std::thread::spawn(move || {
            let cached = files::load_index();

            let refresh = cached.is_empty() || !files::index_is_fresh();

            if !cached.is_empty() {
                let catalog = Arc::new(Catalog::files(cached));

                let _ = sender.send(Discovery::Files(catalog));

                context.request_repaint();
            }

            if refresh {
                let entries = files::scan();

                files::save_index(&entries);

                let catalog = Arc::new(Catalog::files(entries));

                let _ = sender.send(Discovery::Files(catalog));

                context.request_repaint();
            }

            let _ = sender.send(Discovery::FilesFinished);

            context.request_repaint();
        });
    }

    fn invalidate(&mut self, debounce: bool, clear: bool) {
        self.revision = self.revision.wrapping_add(1);

        self.dirty = true;
        self.searching = true;

        self.confirmation = None;
        self.error = None;
        self.notice = None;

        self.deadline = if debounce {
            Instant::now() + self.search_debounce()
        } else {
            Instant::now()
        };

        if clear {
            self.rows.clear();
            self.scroll_offset = 0;
        }

        if let Some(context) = &self.context {
            context.request_repaint_after(if debounce {
                self.search_debounce()
            } else {
                Duration::ZERO
            });
        }
    }

    fn catalog_changed(&mut self) {
        self.revision = self.revision.wrapping_add(1);

        if !self.dirty {
            self.deadline = Instant::now();
        }

        self.dirty = true;
        self.searching = true;

        self.confirmation = None;

        if let Some(context) = &self.context {
            context.request_repaint();
        }
    }

    fn poll_discovery(&mut self) {
        let mut app_changed = false;
        let mut files_changed = false;

        let app_message = self
            .app_receiver
            .as_ref()
            .map(|receiver| receiver.try_recv());

        match app_message {
            Some(Ok(Discovery::Applications(catalog))) => {
                self.applications = catalog;

                self.applications_loading = false;

                self.app_receiver = None;

                app_changed = true;
            }

            Some(Err(mpsc::TryRecvError::Disconnected)) => {
                self.app_receiver = None;
                self.applications_loading = false;
            }

            _ => {}
        }

        let mut messages = Vec::new();

        let mut disconnected = false;

        if let Some(receiver) = &self.file_receiver {
            loop {
                match receiver.try_recv() {
                    Ok(message) => {
                        messages.push(message);
                    }

                    Err(mpsc::TryRecvError::Empty) => break,

                    Err(mpsc::TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }

        for message in messages {
            match message {
                Discovery::Files(catalog) => {
                    self.files = catalog;
                    files_changed = true;
                }

                Discovery::FilesFinished => {
                    self.files_loading = false;
                }

                _ => {}
            }
        }

        if disconnected {
            self.file_receiver = None;
            self.files_loading = false;
        }

        let relevant_app_change = app_changed
            && matches!(
                self.last_category,
                SearchCategory::All | SearchCategory::Applications
            );

        let relevant_file_change = files_changed && self.last_category == SearchCategory::Files;

        if relevant_app_change || relevant_file_change {
            self.catalog_changed();
        }
    }

    fn poll_search(&mut self, state: &mut AppState) {
        let message = self
            .search_worker
            .as_ref()
            .map(|receiver| receiver.try_recv());

        match message {
            Some(Ok(response)) => {
                self.search_worker = None;

                if response.revision != self.revision {
                    return;
                }

                self.rows = response.rows;

                self.searching = false;

                state.selected_index = 0;

                self.scroll_offset = 0;

                self.confirmation = None;
            }

            Some(Err(mpsc::TryRecvError::Disconnected)) => {
                self.search_worker = None;

                if !self.dirty {
                    self.searching = false;

                    self.error = Some("Search worker failed".into());
                }
            }

            _ => {}
        }
    }

    fn start_search(&mut self) {
        if !self.dirty || self.search_worker.is_some() {
            return;
        }

        let Some(context) = self.context.clone() else {
            return;
        };

        let remaining = self.deadline.saturating_duration_since(Instant::now());

        if !remaining.is_zero() {
            context.request_repaint_after(remaining);

            return;
        }

        let query = self.last_query.clone();

        let category = self.last_category;

        let revision = self.revision;

        if query.trim().is_empty() && category == SearchCategory::All {
            self.rows.clear();

            self.scroll_offset = 0;

            self.dirty = false;
            self.searching = false;

            return;
        }

        let catalog = match category {
            SearchCategory::All | SearchCategory::Applications => Arc::clone(&self.applications),

            SearchCategory::Files => Arc::clone(&self.files),

            _ => Arc::new(Catalog::default()),
        };

        let (sender, receiver) = mpsc::channel();

        self.search_worker = Some(receiver);

        self.dirty = false;
        self.searching = true;
        let preferences = self.preferences.clone();
        std::thread::spawn(move || {
            let history = UsageHistory::load();

            let mut engine = SearchEngine::new();

            let matches = lucent_core::smart::search(
                &mut engine,
                &catalog.items,
                &query,
                category,
                &history,
                RESULT_LIMIT,
            );

            let mut rows = Vec::with_capacity(RESULT_LIMIT + 16);

            for result in matches {
                rows.push(Row {
                    item: catalog.items[result.index].clone(),
                    target: catalog.targets[result.index].clone(),
                    score: result.score,
                });
            }

            if category == SearchCategory::All && !preferences.search_applications {
                rows.clear();
            }

            let default_search = category == SearchCategory::All;

            let browser_query = if matches!(category, SearchCategory::All | SearchCategory::Actions)
            {
                lucent_platform::browser::parse_query(&query)
            } else {
                None
            };

            if let Some((mode, text)) = browser_query {
                rows.clear();

                for (result, score) in lucent_platform::browser::search(mode, text) {
                    rows.push(Row {
                        item: result.item.clone(),
                        target: Target::Quick(result),
                        score,
                    });
                }
            } else {
                for (result, score) in quick::search(&query, category, &history) {
                    let is_settings = matches!(
                        &result.kind,
                        QuickKind::System(SystemAction::LucentSettings)
                    );

                    if default_search && !preferences.search_actions && !is_settings {
                        continue;
                    }

                    rows.push(Row {
                        item: result.item.clone(),
                        target: Target::Quick(result),
                        score,
                    });
                }

                if !default_search || preferences.search_workflows {
                    for (result, score) in lucent_core::workflows::search(&query, category) {
                        rows.push(Row {
                            item: result.item.clone(),
                            target: Target::Quick(result),
                            score,
                        });
                    }
                }

                if !default_search || preferences.search_plugins {
                    for (result, score) in lucent_core::plugins::search(&query, category) {
                        rows.push(Row {
                            item: result.item.clone(),
                            target: Target::Quick(result),
                            score,
                        });
                    }
                }
            }
            rows.sort_unstable_by(|a, b| {
                b.score
                    .cmp(&a.score)
                    .then_with(|| a.item.title.cmp(&b.item.title))
                    .then_with(|| a.item.id.cmp(&b.item.id))
            });

            rows.truncate(RESULT_LIMIT);

            let _ = sender.send(SearchResponse { revision, rows });

            context.request_repaint();
        });
    }

    pub fn refresh(&mut self, state: &mut AppState) {
        if state.category == SearchCategory::Clipboard {
            if let Some(context) = self.context.clone() {
                self.clipboard_view.refresh(&context, state);
            }

            return;
        }

        self.clipboard_view.leave();
        let category_changed = state.category != self.last_category;

        let query_changed = state.query != self.last_query;

        if category_changed || query_changed {
            self.last_query = state.query.clone();

            self.last_category = state.category;

            let empty = state.query.trim().is_empty() && state.category == SearchCategory::All;

            self.invalidate(!category_changed && !empty, category_changed || empty);
        }

        if state.category == SearchCategory::Files {
            self.start_files();
        }

        self.poll_discovery();

        self.poll_search(state);

        self.start_search();

        state.selected_index = state.selected_index.min(self.rows.len().saturating_sub(1));

        self.scroll_offset = self
            .scroll_offset
            .min(self.rows.len().saturating_sub(VISIBLE_ROWS));
    }

    fn ensure_visible(&mut self, index: usize) {
        if index < self.scroll_offset {
            self.scroll_offset = index;
        }

        if index >= self.scroll_offset + VISIBLE_ROWS {
            self.scroll_offset = index + 1 - VISIBLE_ROWS;
        }
    }

    fn ready(&self) -> bool {
        !self.searching && !self.dirty
    }

    fn activate(&mut self, context: &egui::Context, state: &AppState, confirmed: bool) -> bool {
        if !self.ready() || self.last_query != state.query || self.last_category != state.category {
            return false;
        }

        let Some(row) = self.rows.get(state.selected_index).cloned() else {
            return false;
        };

        self.error = None;
        self.notice = None;

        let record_usage = matches!(&row.target, Target::Application(_) | Target::File(_));

        let result = match &row.target {
            Target::Application(application) => apps::launch(application),

            Target::File(file) => files::open(&file.path),

            Target::Quick(quick) => {
                if let QuickKind::Copy(value) = &quick.kind {
                    context.copy_text(value.clone());

                    self.notice = Some("Result copied".into());

                    context.request_repaint();

                    return false;
                }

                if quick.confirmation {
                    if !confirmed {
                        self.confirmation = Some(row.item.id.clone());

                        self.confirm_selected = false;

                        context.request_repaint();

                        return false;
                    }

                    if self.confirmation.as_deref() != Some(row.item.id.as_str()) {
                        return false;
                    }
                }

                actions::execute(&quick.kind, confirmed)
            }
        };

        self.confirmation = None;

        match result {
            Ok(()) => {
                if record_usage {
                    self.history.record(&row.item.id);
                }

                if matches!(
                    &row.target,
                    Target::Quick(QuickResult {
                        kind: QuickKind::Control(_),
                        ..
                    })
                ) {
                    self.notice = Some("Setting applied".into());

                    context.request_repaint();

                    return false;
                }

                true
            }

            Err(error) => {
                self.error = Some(error);

                context.request_repaint();

                false
            }
        }
    }

    pub fn keyboard(&mut self, context: &egui::Context, state: &mut AppState) -> bool {
        if state.category == SearchCategory::Clipboard {
            return self.clipboard_view.keyboard(context, state);
        }
        let editing = context.input(|input| {
            input.events.iter().any(|event| {
                matches!(
                    event,
                    egui::Event::Text(_)
                        | egui::Event::Paste(_)
                        | egui::Event::Cut
                        | egui::Event::Key {
                            key: egui::Key::Backspace | egui::Key::Delete,
                            pressed: true,
                            ..
                        }
                )
            })
        });

        let down = context
            .input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown));

        let up =
            context.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp));

        let enter =
            context.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Enter));

        if editing || !self.ready() || self.rows.is_empty() {
            return false;
        }

        if self.confirmation.is_some() {
            let left = context
                .input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft));

            let right = context
                .input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight));

            if left || up {
                self.confirm_selected = false;
                context.request_repaint();
            }

            if right || down {
                self.confirm_selected = true;
                context.request_repaint();
            }

            if enter {
                let repeated = context.input(|input| {
                    input.events.iter().any(|event| {
                        matches!(
                            event,
                            egui::Event::Key {
                                key: egui::Key::Enter,
                                repeat: true,
                                ..
                            }
                        )
                    })
                });

                if repeated {
                    return false;
                }

                if self.confirm_selected {
                    return self.activate(context, state, true);
                }

                self.confirmation = None;
                self.confirm_selected = false;

                context.request_repaint();
            }

            return false;
        }

        if down || up {
            if down {
                state.select_next(self.rows.len());
            }

            if up {
                state.select_previous(self.rows.len());
            }

            self.ensure_visible(state.selected_index);

            self.confirmation = None;
            self.error = None;
            self.notice = None;

            context.request_repaint();
        }

        if enter {
            self.confirm_selected = false;

            return self.activate(context, state, false);
        }

        false
    }

    fn texture(
        &mut self,
        context: &egui::Context,
        application: &Application,
    ) -> Option<TextureHandle> {
        let path = application.icon_path.as_ref()?;

        if let Some(texture) = self.icons.get(path) {
            return texture.clone();
        }

        let texture = apps::load_icon(path, 128).map(|icon| {
            let image =
                egui::ColorImage::from_rgba_unmultiplied([icon.width, icon.height], &icon.rgba);

            context.load_texture(path.to_string_lossy(), image, TextureOptions::LINEAR)
        });

        self.icons.insert(path.clone(), texture.clone());

        texture
    }

    fn paint_icon(
        &mut self,
        painter: &egui::Painter,
        context: &egui::Context,
        row: &Row,
        rect: Rect,
        color: Color32,
        opacity: f32,
    ) {
        match &row.target {
            Target::File(file) => {
                paint_file_icon(painter, rect, file, color);
            }

            Target::Application(application) => {
                if let Some(texture) = self.texture(context, application) {
                    let size = texture.size_vec2();

                    let scale = (rect.width() / size.x).min(rect.height() / size.y);

                    painter.image(
                        texture.id(),
                        Rect::from_center_size(rect.center(), size * scale),
                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                        Color32::WHITE.gamma_multiply(opacity),
                    );
                } else {
                    painter.rect_filled(rect, CornerRadius::same(9), color.gamma_multiply(0.14));

                    let initial = row
                        .item
                        .title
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

            Target::Quick(quick) => {
                let accent = match &quick.kind {
                    QuickKind::Copy(_) => Color32::from_rgb(95, 165, 235),

                    QuickKind::Website(_) => Color32::from_rgb(65, 165, 150),

                    _ if quick.confirmation => Color32::from_rgb(215, 120, 95),

                    _ => color,
                };

                painter.rect_filled(
                    rect,
                    CornerRadius::same(if rect.width() > 70.0 { 22 } else { 9 }),
                    accent.gamma_multiply(opacity * 0.16),
                );
                if matches!(&quick.kind, QuickKind::System(SystemAction::Shutdown)) {
                    let center = rect.center();
                    let scale = rect.width() / 35.0;

                    let radius = 9.0 * scale;

                    let stroke = egui::Stroke::new(2.0 * scale, accent.gamma_multiply(opacity));

                    let mut points = Vec::with_capacity(49);

                    let start = -50.0_f32.to_radians();
                    let end = 230.0_f32.to_radians();

                    for i in 0..=48 {
                        let t = i as f32 / 48.0;
                        let angle = start + (end - start) * t;

                        points.push(center + vec2(angle.cos() * radius, angle.sin() * radius));
                    }

                    painter.add(egui::Shape::line(points, stroke));

                    painter.line_segment(
                        [
                            center + vec2(0.0, -12.0 * scale),
                            center + vec2(0.0, -scale),
                        ],
                        stroke,
                    );

                    return;
                }
                if matches!(&quick.kind, QuickKind::System(SystemAction::Logout)) {
                    let center = rect.center();
                    let scale = rect.width() / 35.0;

                    let stroke = egui::Stroke::new(1.8 * scale, accent.gamma_multiply(opacity));

                    let p = |x: f32, y: f32| center + vec2(x, y) * scale;

                    painter.add(egui::Shape::line(
                        vec![p(-9.0, 11.0), p(-9.0, -11.0), p(5.0, -11.0), p(5.0, 11.0)],
                        stroke,
                    ));

                    painter.add(egui::Shape::line(
                        vec![p(-9.0, -11.0), p(-1.0, -7.0), p(-1.0, 14.0), p(-9.0, 11.0)],
                        stroke,
                    ));

                    painter.circle_filled(
                        p(-3.5, 3.0),
                        0.9 * scale,
                        accent.gamma_multiply(opacity),
                    );

                    painter.line_segment([p(2.0, 0.0), p(12.0, 0.0)], stroke);

                    painter.add(egui::Shape::line(
                        vec![p(8.0, -4.0), p(12.0, 0.0), p(8.0, 4.0)],
                        stroke,
                    ));

                    return;
                }
                if let QuickKind::Control(action) = &quick.kind {
                    use lucent_core::controls::ControlAction::*;

                    let center = rect.center();
                    let scale = rect.width() / 35.0;

                    let color = accent.gamma_multiply(opacity);

                    let stroke = egui::Stroke::new(1.7 * scale, color);

                    let p = |x: f32, y: f32| center + vec2(x, y) * scale;

                    match action {
                        Volume(_) | VolumeIncrease(_) | VolumeDecrease(_) | Mute | Unmute
                        | ToggleMute => {
                            painter.add(egui::Shape::line(
                                vec![
                                    p(-12.0, -4.0),
                                    p(-7.0, -4.0),
                                    p(-1.0, -10.0),
                                    p(-1.0, 10.0),
                                    p(-7.0, 4.0),
                                    p(-12.0, 4.0),
                                    p(-12.0, -4.0),
                                ],
                                stroke,
                            ));

                            if matches!(action, Mute) {
                                painter.line_segment([p(4.0, -5.0), p(12.0, 5.0)], stroke);

                                painter.line_segment([p(12.0, -5.0), p(4.0, 5.0)], stroke);
                            } else {
                                for radius in [7.0_f32, 12.0] {
                                    let points = (0..=20)
                                        .map(|i| {
                                            let angle = -0.8 + 1.6 * i as f32 / 20.0;

                                            p(radius * angle.cos(), radius * angle.sin())
                                        })
                                        .collect::<Vec<_>>();

                                    painter.add(egui::Shape::line(points, stroke));
                                }
                            }
                        }

                        Brightness(_) | BrightnessIncrease(_) | BrightnessDecrease(_) => {
                            painter.circle_stroke(center, 5.2 * scale, stroke);

                            for i in 0..8 {
                                let angle = std::f32::consts::TAU * i as f32 / 8.0;

                                painter.line_segment(
                                    [
                                        p(angle.cos() * 8.0, angle.sin() * 8.0),
                                        p(angle.cos() * 12.0, angle.sin() * 12.0),
                                    ],
                                    stroke,
                                );
                            }
                        }

                        Wifi(enabled) => {
                            for radius in [6.0_f32, 11.0, 16.0] {
                                let points = (0..=24)
                                    .map(|i| {
                                        let angle = -2.3 + 1.46 * i as f32 / 24.0;

                                        p(radius * angle.cos(), 8.0 + radius * angle.sin())
                                    })
                                    .collect::<Vec<_>>();

                                painter.add(egui::Shape::line(points, stroke));
                            }

                            painter.circle_filled(p(0.0, 8.0), 1.8 * scale, color);

                            if !enabled {
                                painter.line_segment([p(-12.0, -12.0), p(12.0, 12.0)], stroke);
                            }
                        }

                        Bluetooth(enabled) => {
                            painter.add(egui::Shape::line(
                                vec![
                                    p(-8.0, -7.0),
                                    p(7.0, 7.0),
                                    p(0.0, 13.0),
                                    p(0.0, -13.0),
                                    p(7.0, -7.0),
                                    p(-8.0, 7.0),
                                ],
                                stroke,
                            ));

                            if !enabled {
                                painter.line_segment([p(-12.0, -12.0), p(12.0, 12.0)], stroke);
                            }
                        }

                        Performance => {
                            painter.add(egui::Shape::line(
                                vec![
                                    p(2.0, -13.0),
                                    p(-9.0, 2.0),
                                    p(-1.0, 2.0),
                                    p(-3.0, 13.0),
                                    p(9.0, -3.0),
                                    p(1.0, -3.0),
                                    p(2.0, -13.0),
                                ],
                                stroke,
                            ));
                        }

                        Balanced | PowerSaver => {
                            painter.rect_stroke(
                                Rect::from_center_size(p(-1.5, 0.0), vec2(21.0, 14.0) * scale),
                                CornerRadius::same(3),
                                stroke,
                                egui::StrokeKind::Inside,
                            );

                            painter.line_segment([p(11.0, -3.0), p(11.0, 3.0)], stroke);

                            let width = if matches!(action, PowerSaver) {
                                7.0
                            } else {
                                12.0
                            };

                            painter.rect_filled(
                                Rect::from_min_size(p(-8.0, -4.0), vec2(width, 8.0) * scale),
                                CornerRadius::same(2),
                                color,
                            );
                        }
                    }

                    return;
                }
                if matches!(&quick.kind, QuickKind::Workflow(_)) {
                    let center = rect.center();

                    let scale = rect.width() / 35.0;

                    let color = accent.gamma_multiply(opacity);

                    let stroke = egui::Stroke::new(1.7 * scale, color);

                    let p = |x: f32, y: f32| center + vec2(x, y) * scale;

                    painter.line_segment([p(0.0, -6.0), p(0.0, 0.0)], stroke);

                    painter.line_segment([p(-9.0, 0.0), p(9.0, 0.0)], stroke);

                    painter.line_segment([p(-9.0, 0.0), p(-9.0, 5.0)], stroke);

                    painter.line_segment([p(9.0, 0.0), p(9.0, 5.0)], stroke);

                    for (x, y) in [(0.0, -10.0), (-9.0, 9.0), (9.0, 9.0)] {
                        painter.rect_stroke(
                            Rect::from_center_size(p(x, y), vec2(8.0, 8.0) * scale),
                            CornerRadius::same(2),
                            stroke,
                            egui::StrokeKind::Inside,
                        );
                    }

                    return;
                }
                let factor = if quick.symbol.chars().count() > 2 {
                    0.25
                } else {
                    0.48
                };

                painter.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    &quick.symbol,
                    FontId::proportional(rect.height() * factor),
                    accent.gamma_multiply(opacity),
                );
            }
        }
    }

    fn truncate(text: &str, length: usize) -> String {
        if text.chars().count() <= length {
            return text.to_string();
        }

        let mut result: String = text.chars().take(length.saturating_sub(1)).collect();

        result.push('…');

        result
    }

    fn wrapped(painter: &egui::Painter, text: &str, rect: Rect, font: FontId, color: Color32) {
        let painter = painter.with_clip_rect(rect.intersect(painter.clip_rect()));

        let galley = painter.layout(text.to_string(), font, color, rect.width());

        painter.galley(
            pos2(rect.center().x - galley.size().x * 0.5, rect.top()),
            galley,
            color,
        );
    }

    fn button(
        ui: &mut egui::Ui,
        painter: &egui::Painter,
        rect: Rect,
        id: &'static str,
        text: &str,
        color: Color32,
        enabled: bool,
    ) -> bool {
        let hitbox = rect.intersect(ui.clip_rect());

        if hitbox.width() <= 0.0 || hitbox.height() <= 0.0 {
            return false;
        }

        let response = ui.interact(hitbox, Id::new(id), Sense::click());

        let strength = if !enabled {
            0.04
        } else if response.hovered() {
            0.18
        } else {
            0.09
        };

        painter.rect_filled(rect, CornerRadius::same(16), color.gamma_multiply(strength));

        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            text,
            FontId::proportional(12.0),
            color.gamma_multiply(if enabled { 1.0 } else { 0.5 }),
        );

        if response.hovered() && enabled {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }

        response.clicked() && enabled
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_application(
        &mut self,
        ui: &mut egui::Ui,
        painter: &egui::Painter,
        preview: Rect,
        row: &Row,
        application: &Application,
        primary: Color32,
        secondary: Color32,
        alpha: f32,
    ) -> bool {
        let center = pos2(preview.center().x, preview.top() + 100.0);

        self.paint_icon(
            painter,
            ui.ctx(),
            row,
            Rect::from_center_size(center, vec2(100.0, 100.0)),
            primary,
            alpha,
        );

        painter.text(
            center + vec2(0.0, 74.0),
            Align2::CENTER_CENTER,
            Self::truncate(&row.item.title, 30),
            FontId::proportional(23.0),
            primary,
        );

        painter.text(
            center + vec2(0.0, 102.0),
            Align2::CENTER_CENTER,
            "Application",
            FontId::proportional(13.0),
            secondary,
        );

        Self::wrapped(
            painter,
            &Self::truncate(&row.item.description, 180),
            Rect::from_min_max(
                pos2(preview.left() + 15.0, center.y + 128.0),
                pos2(preview.right() - 15.0, preview.bottom() - 105.0),
            ),
            FontId::proportional(13.0),
            secondary,
        );

        painter.text(
            pos2(center.x, preview.bottom() - 92.0),
            Align2::CENTER_CENTER,
            Self::truncate(&application.executable, 48),
            FontId::proportional(11.0),
            secondary,
        );

        Self::button(
            ui,
            painter,
            Rect::from_center_size(pos2(center.x, preview.bottom() - 48.0), vec2(150.0, 34.0)),
            "launch-application",
            "Open Application",
            primary,
            alpha > 0.85 && self.ready(),
        )
    }

    fn draw_file(
        &mut self,
        ui: &mut egui::Ui,
        painter: &egui::Painter,
        preview: Rect,
        file: &FileEntry,
        palette: &Palette,
        alpha: f32,
    ) -> bool {
        let primary = palette.primary.gamma_multiply(alpha);

        let secondary = palette.secondary.gamma_multiply(alpha);

        let thumbnail = Rect::from_min_max(
            pos2(preview.left() + 8.0, preview.top() + 20.0),
            pos2(preview.right() - 8.0, preview.top() + 205.0),
        );

        self.file_preview
            .draw(ui.ctx(), painter, file, thumbnail, palette, alpha);

        let x = preview.center().x;

        painter.text(
            pos2(x, preview.top() + 230.0),
            Align2::CENTER_CENTER,
            Self::truncate(&file.name, 33),
            FontId::proportional(17.0),
            primary,
        );

        painter.text(
            pos2(x, preview.top() + 254.0),
            Align2::CENTER_CENTER,
            format!("{}  ·  {}", file.kind(), file.size_label(),),
            FontId::proportional(12.0),
            secondary,
        );

        painter.text(
            pos2(x, preview.top() + 274.0),
            Align2::CENTER_CENTER,
            format!("Modified {}", file.modified_label(),),
            FontId::proportional(11.0),
            secondary,
        );

        let path = file
            .path
            .parent()
            .unwrap_or(file.path.as_path())
            .to_string_lossy();

        painter.text(
            pos2(x, preview.top() + 296.0),
            Align2::CENTER_CENTER,
            Self::truncate(&path, 52),
            FontId::proportional(11.0),
            secondary,
        );

        let enabled = alpha > 0.85 && self.ready();

        let launch = Self::button(
            ui,
            painter,
            Rect::from_center_size(pos2(x, preview.bottom() - 74.0), vec2(160.0, 32.0)),
            "open-file",
            if file.directory {
                "Open Folder"
            } else {
                "Open File"
            },
            primary,
            enabled,
        );

        if Self::button(
            ui,
            painter,
            Rect::from_center_size(pos2(x - 75.0, preview.bottom() - 35.0), vec2(142.0, 30.0)),
            "reveal-file",
            "Show in Folder",
            primary,
            enabled,
        ) {
            match files::reveal(&file.path) {
                Ok(()) => {
                    self.notice = Some("Folder opened".into());
                }

                Err(error) => {
                    self.error = Some(error);
                }
            }
        }

        if Self::button(
            ui,
            painter,
            Rect::from_center_size(pos2(x + 75.0, preview.bottom() - 35.0), vec2(142.0, 30.0)),
            "copy-file-path",
            "Copy Path",
            primary,
            enabled,
        ) {
            ui.ctx().copy_text(file.path.to_string_lossy().into_owned());

            self.notice = Some("Path copied".into());
        }

        launch
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_quick(
        &mut self,
        ui: &mut egui::Ui,
        painter: &egui::Painter,
        preview: Rect,
        row: &Row,
        quick: &QuickResult,
        primary: Color32,
        secondary: Color32,
        alpha: f32,
    ) -> (bool, bool) {
        let x = preview.center().x;

        let enabled = alpha > 0.85 && self.ready();

        let confirming = self.confirmation.as_deref() == Some(row.item.id.as_str());

        if let QuickKind::Copy(value) = &quick.kind {
            painter.text(
                pos2(x, preview.top() + 56.0),
                Align2::CENTER_CENTER,
                &quick.item.description,
                FontId::proportional(14.0),
                secondary,
            );

            Self::wrapped(
                painter,
                &quick.detail,
                Rect::from_min_max(
                    pos2(preview.left() + 20.0, preview.top() + 91.0),
                    pos2(preview.right() - 20.0, preview.top() + 158.0),
                ),
                FontId::proportional(17.0),
                secondary,
            );

            let size = if value.chars().count() > 20 {
                24.0
            } else if value.chars().count() > 13 {
                32.0
            } else {
                44.0
            };

            Self::wrapped(
                painter,
                value,
                Rect::from_min_max(
                    pos2(preview.left() + 12.0, preview.top() + 166.0),
                    pos2(preview.right() - 12.0, preview.bottom() - 115.0),
                ),
                FontId::proportional(size),
                primary,
            );

            let clicked = Self::button(
                ui,
                painter,
                Rect::from_center_size(pos2(x, preview.bottom() - 62.0), vec2(165.0, 36.0)),
                "copy-calculation",
                "Copy Result",
                primary,
                enabled,
            );

            return (clicked, false);
        }

        let command = matches!(&quick.kind, QuickKind::Command(_),);

        self.paint_icon(
            painter,
            ui.ctx(),
            row,
            Rect::from_center_size(pos2(x, preview.top() + 78.0), vec2(80.0, 80.0)),
            primary,
            alpha,
        );

        Self::wrapped(
            painter,
            &Self::truncate(&quick.item.title, 70),
            Rect::from_min_max(
                pos2(preview.left() + 12.0, preview.top() + 134.0),
                pos2(preview.right() - 12.0, preview.top() + 195.0),
            ),
            FontId::proportional(21.0),
            primary,
        );

        let is_workflow = matches!(&quick.kind, QuickKind::Workflow(_),);

        let detail_rect = Rect::from_min_max(
            pos2(preview.left() + 16.0, preview.top() + 204.0),
            pos2(preview.right() - 16.0, preview.bottom() - 102.0),
        );

        if is_workflow {
            ui.scope_builder(egui::UiBuilder::new().max_rect(detail_rect), |ui| {
                ui.set_clip_rect(detail_rect.intersect(painter.clip_rect()));

                egui::ScrollArea::vertical()
                    .id_salt(("workflow-preview", row.item.id.as_str()))
                    .max_height(detail_rect.height())
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(detail_rect.width() - 12.0);

                        for line in quick.detail.lines() {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(line).size(13.0).color(secondary),
                                )
                                .wrap(),
                            );

                            ui.add_space(4.0);
                        }
                    });
            });
        } else {
            let detail = if command {
                quick.detail.clone()
            } else {
                Self::truncate(&quick.detail, 220)
            };

            Self::wrapped(
                painter,
                &detail,
                detail_rect,
                if command {
                    FontId::monospace(12.0)
                } else {
                    FontId::proportional(13.0)
                },
                secondary,
            );
        }

        if confirming {
            painter.text(
                pos2(x, preview.bottom() - 89.0),
                Align2::CENTER_CENTER,
                if command {
                    "Run the displayed command?"
                } else if is_workflow {
                    "Review and confirm this workflow?"
                } else {
                    "Confirm this system action?"
                },
                FontId::proportional(12.0),
                Color32::from_rgb(220, 130, 95).gamma_multiply(alpha),
            );

            let cancel_rect =
                Rect::from_center_size(pos2(x - 75.0, preview.bottom() - 48.0), vec2(140.0, 34.0));

            let confirm_rect =
                Rect::from_center_size(pos2(x + 75.0, preview.bottom() - 48.0), vec2(140.0, 34.0));

            let selection_rect = if self.confirm_selected {
                confirm_rect
            } else {
                cancel_rect
            };

            painter.rect_filled(
                selection_rect,
                CornerRadius::same(16),
                Color32::from_rgba_unmultiplied(80, 140, 240, 65).gamma_multiply(alpha),
            );

            painter.rect_stroke(
                selection_rect,
                CornerRadius::same(16),
                egui::Stroke::new(
                    1.4_f32,
                    Color32::from_rgb(110, 165, 255).gamma_multiply(alpha),
                ),
                egui::StrokeKind::Inside,
            );

            let cancel = Self::button(
                ui,
                painter,
                cancel_rect,
                "cancel-system-action",
                "Cancel",
                primary,
                enabled,
            );

            let confirm = Self::button(
                ui,
                painter,
                confirm_rect,
                "confirm-system-action",
                if command { "Run Command" } else { "Confirm" },
                Color32::from_rgb(220, 110, 95).gamma_multiply(alpha),
                enabled,
            );

            if cancel {
                self.confirmation = None;
                self.confirm_selected = false;

                ui.ctx().request_repaint();
            }

            return (confirm, confirm);
        }

        let clicked = Self::button(
            ui,
            painter,
            Rect::from_center_size(pos2(x, preview.bottom() - 48.0), vec2(165.0, 36.0)),
            "run-quick-action",
            &quick.button,
            primary,
            enabled,
        );

        (clicked, false)
    }

    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        state: &mut AppState,
        palette: &Palette,
        panel: Rect,
        alpha: f32,
    ) -> bool {
        if state.category == SearchCategory::Clipboard {
            return self.clipboard_view.draw(ui, state, palette, panel, alpha);
        }
        let split = panel.left() + panel.width() * 0.52;

        let painter = ui.painter().with_clip_rect(panel.intersect(ui.clip_rect()));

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
            SearchCategory::All => "Search Results",

            SearchCategory::Applications => "Applications",

            SearchCategory::Files => "Files",

            SearchCategory::Actions => "Actions",

            SearchCategory::Clipboard => "Clipboard",
        };

        painter.text(
            pos2(panel.left() + 24.0, panel.top() + 22.0),
            Align2::LEFT_CENTER,
            heading,
            FontId::proportional(14.0),
            secondary,
        );

        if self.rows.is_empty() {
            if self.searching {
                return false;
            }

            let message = if let Some(error) = &self.error {
                error.as_str()
            } else {
                match state.category {
                    SearchCategory::Clipboard => "Clipboard history coming soon",

                    SearchCategory::Files if self.files_loading => "Indexing files…",

                    SearchCategory::All | SearchCategory::Applications
                        if self.applications_loading =>
                    {
                        "Loading applications…"
                    }

                    _ => "No results found",
                }
            };

            painter.text(
                pos2((panel.left() + split) * 0.5, panel.center().y),
                Align2::CENTER_CENTER,
                message,
                FontId::proportional(15.0),
                secondary,
            );

            return false;
        }

        let count = if self.rows.len() >= RESULT_LIMIT {
            format!("{RESULT_LIMIT}+")
        } else {
            self.rows.len().to_string()
        };

        painter.text(
            pos2(split - 20.0, panel.top() + 22.0),
            Align2::RIGHT_CENTER,
            count,
            FontId::proportional(12.0),
            secondary,
        );

        let list_top = panel.top() + 42.0;

        let list_rect = Rect::from_min_max(
            pos2(panel.left() + 10.0, list_top),
            pos2(split - 10.0, panel.bottom() - 24.0),
        );

        let inside = ui.ctx().input(|input| {
            input
                .pointer
                .hover_pos()
                .map(|p| list_rect.contains(p))
                .unwrap_or(false)
        });

        if inside && alpha > 0.8 {
            let scroll = ui.ctx().input(|input| input.smooth_scroll_delta.y);

            let maximum = self.rows.len().saturating_sub(VISIBLE_ROWS);

            if scroll < -2.0 {
                self.scroll_offset = (self.scroll_offset + 1).min(maximum);
            } else if scroll > 2.0 {
                self.scroll_offset = self.scroll_offset.saturating_sub(1);
            }
        }

        let end = (self.scroll_offset + VISIBLE_ROWS).min(self.rows.len());

        let list_painter = painter.with_clip_rect(list_rect.intersect(ui.clip_rect()));

        let mut activate = false;
        let mut confirmed = false;

        for position in self.scroll_offset..end {
            let row = self.rows[position].clone();

            let rect = Rect::from_min_size(
                pos2(
                    list_rect.left(),
                    list_top + (position - self.scroll_offset) as f32 * ROW_HEIGHT,
                ),
                vec2(list_rect.width(), ROW_HEIGHT - 4.0),
            );

            let hitbox = rect.intersect(list_rect).intersect(ui.clip_rect());

            if hitbox.width() <= 0.0 || hitbox.height() <= 0.0 {
                continue;
            }

            let response = ui.interact(
                hitbox,
                Id::new(("search-result", row.item.id.as_str())),
                Sense::click(),
            );

            if state.selected_index == position {
                let color = if palette.dark {
                    Color32::from_rgba_unmultiplied(100, 150, 255, 65)
                } else {
                    Color32::from_rgba_unmultiplied(50, 100, 220, 35)
                };

                list_painter.rect_filled(rect, CornerRadius::same(12), color.gamma_multiply(alpha));
            } else if response.hovered() {
                list_painter.rect_filled(
                    rect,
                    CornerRadius::same(12),
                    primary.gamma_multiply(0.07),
                );
            }

            self.paint_icon(
                &list_painter,
                ui.ctx(),
                &row,
                Rect::from_center_size(pos2(rect.left() + 27.0, rect.center().y), vec2(35.0, 35.0)),
                primary,
                alpha,
            );

            let subtitle = match &row.target {
                Target::File(file) => {
                    format!(
                        "{} · {}",
                        file.kind(),
                        file.path
                            .parent()
                            .unwrap_or(file.path.as_path(),)
                            .to_string_lossy(),
                    )
                }

                _ if row.item.description.is_empty() => "Application".into(),

                _ => row.item.description.clone(),
            };

            let text_painter = list_painter.with_clip_rect(Rect::from_min_max(
                pos2(rect.left() + 55.0, rect.top()),
                pos2(rect.right() - 10.0, rect.bottom()),
            ));

            text_painter.text(
                pos2(rect.left() + 55.0, rect.center().y - 7.0),
                Align2::LEFT_CENTER,
                Self::truncate(&row.item.title, 38),
                FontId::proportional(16.0),
                primary,
            );

            text_painter.text(
                pos2(rect.left() + 55.0, rect.center().y + 12.0),
                Align2::LEFT_CENTER,
                Self::truncate(&subtitle, 52),
                FontId::proportional(11.0),
                secondary,
            );

            if alpha > 0.85 && self.ready() {
                if response.clicked() {
                    if state.selected_index != position {
                        self.confirmation = None;
                    }

                    state.selected_index = position;

                    self.notice = None;
                    self.error = None;

                    ui.ctx().memory_mut(|memory| {
                        memory.request_focus(Id::new("lucent-search"));
                    });

                    ui.ctx().request_repaint();
                }

                if response.double_clicked() {
                    state.selected_index = position;

                    activate = true;
                }
            }
        }

        let preview = Rect::from_min_max(
            pos2(split + 16.0, panel.top()),
            pos2(panel.right() - 16.0, panel.bottom()),
        );

        let preview_painter = painter.with_clip_rect(preview.intersect(ui.clip_rect()));

        let selected = self.rows.get(state.selected_index).cloned();

        if let Some(row) = selected {
            match &row.target {
                Target::Application(application) => {
                    activate |= self.draw_application(
                        ui,
                        &preview_painter,
                        preview,
                        &row,
                        application,
                        primary,
                        secondary,
                        alpha,
                    );
                }

                Target::File(file) => {
                    activate |= self.draw_file(ui, &preview_painter, preview, file, palette, alpha);
                }

                Target::Quick(quick) => {
                    let (clicked, accepted) = self.draw_quick(
                        ui,
                        &preview_painter,
                        preview,
                        &row,
                        quick,
                        primary,
                        secondary,
                        alpha,
                    );

                    activate |= clicked;

                    confirmed |= accepted;
                }
            }
        }

        let footer = if self.files_loading && state.category == SearchCategory::Files {
            "↑ ↓ Navigate     ↵ Open     · Indexing…"
        } else if self.confirmation.is_some() {
            "← → Choose     ↵ Confirm selection"
        } else {
            "↑ ↓ Navigate     ↵ Select"
        };

        painter.text(
            pos2(panel.left() + 24.0, panel.bottom() - 14.0),
            Align2::LEFT_CENTER,
            footer,
            FontId::proportional(11.0),
            secondary,
        );

        if let Some(error) = &self.error {
            painter.text(
                pos2(preview.center().x, preview.bottom() - 10.0),
                Align2::CENTER_CENTER,
                Self::truncate(error, 48),
                FontId::proportional(11.0),
                Color32::from_rgb(220, 85, 85),
            );
        } else if let Some(notice) = &self.notice {
            painter.text(
                pos2(preview.center().x, preview.bottom() - 10.0),
                Align2::CENTER_CENTER,
                notice,
                FontId::proportional(11.0),
                secondary,
            );
        }

        activate && self.activate(ui.ctx(), state, confirmed)
    }
}
