use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Id, Rect, Sense, pos2, vec2};

use lucent_core::{
    AppState, SearchCategory,
    history::UsageHistory,
    search::{SearchEngine, SearchItem},
};

use lucent_platform::{
    clipboard::{self, ClipboardEntry},
    files::FileEntry,
};

use crate::theme::Palette;

use super::file_preview::FilePreview;

use std::sync::mpsc::{self, Receiver};

const ROW_HEIGHT: f32 = 52.0;
const VISIBLE_ROWS: usize = 7;

pub struct ClipboardView {
    entries: Vec<ClipboardEntry>,
    matches: Vec<usize>,

    engine: Option<SearchEngine>,

    preview: FilePreview,

    receiver: Option<Receiver<Vec<ClipboardEntry>>>,
    restore_receiver: Option<Receiver<Result<(), String>>>,

    active: bool,
    last_query: String,
    scroll: usize,

    clear_confirm: bool,
    notice: Option<String>,
}

impl ClipboardView {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            matches: Vec::new(),

            engine: None,

            preview: FilePreview::new(),

            receiver: None,
            restore_receiver: None,

            active: false,
            last_query: String::new(),
            scroll: 0,

            clear_confirm: false,
            notice: None,
        }
    }

    fn reload(&mut self, ctx: &egui::Context) {
        if self.receiver.is_some() {
            return;
        }

        let (sender, receiver) = mpsc::channel();

        self.receiver = Some(receiver);

        let ctx = ctx.clone();

        std::thread::spawn(move || {
            let entries = clipboard::load();

            let _ = sender.send(entries);

            ctx.request_repaint();
        });
    }

    pub fn leave(&mut self) {
        if !self.active {
            return;
        }

        self.active = false;

        self.entries.clear();
        self.matches.clear();

        self.engine = None;

        self.preview = FilePreview::new();

        self.receiver = None;
        self.restore_receiver = None;

        self.last_query.clear();

        self.scroll = 0;
        self.clear_confirm = false;
        self.notice = None;
    }

    fn filter(&mut self, state: &mut AppState) {
        if state.query.trim().is_empty() {
            self.matches = (0..self.entries.len()).collect();
        } else {
            let items: Vec<SearchItem> = self
                .entries
                .iter()
                .map(|entry| SearchItem {
                    id: entry.id.clone(),
                    title: entry.title.clone(),

                    description: entry
                        .text
                        .as_deref()
                        .unwrap_or("Image")
                        .chars()
                        .take(4096)
                        .collect(),

                    keywords: if entry.image {
                        "image picture screenshot photo".into()
                    } else {
                        "text clipboard".into()
                    },

                    category: SearchCategory::Clipboard,
                })
                .collect();

            let engine = self.engine.get_or_insert_with(SearchEngine::new);

            self.matches = engine
                .search(
                    &items,
                    &state.query,
                    SearchCategory::Clipboard,
                    &UsageHistory::default(),
                    100,
                )
                .into_iter()
                .map(|result| result.index)
                .collect();
        }

        self.last_query = state.query.clone();

        state.selected_index = 0;

        self.scroll = 0;
        self.clear_confirm = false;
    }

    pub fn refresh(&mut self, ctx: &egui::Context, state: &mut AppState) {
        if !self.active {
            self.active = true;
            self.reload(ctx);
        }

        let message = self.receiver.as_ref().map(|receiver| receiver.try_recv());

        match message {
            Some(Ok(entries)) => {
                self.receiver = None;

                self.entries = entries;

                self.filter(state);
            }

            Some(Err(mpsc::TryRecvError::Disconnected)) => {
                self.receiver = None;

                self.notice = Some("Could not load history".into());
            }

            _ => {}
        }

        let restored = self
            .restore_receiver
            .as_ref()
            .map(|receiver| receiver.try_recv());

        match restored {
            Some(Ok(result)) => {
                self.restore_receiver = None;

                self.notice = Some(match result {
                    Ok(()) => "Copied to clipboard".into(),
                    Err(error) => error,
                });
            }

            Some(Err(mpsc::TryRecvError::Disconnected)) => {
                self.restore_receiver = None;

                self.notice = Some("Clipboard operation failed".into());
            }

            _ => {}
        }

        if state.query != self.last_query {
            self.filter(state);
            self.notice = None;
        }

        state.selected_index = state
            .selected_index
            .min(self.matches.len().saturating_sub(1));
    }

    fn selected(&self, state: &AppState) -> Option<&ClipboardEntry> {
        let index = *self.matches.get(state.selected_index)?;

        self.entries.get(index)
    }

    fn ensure_visible(&mut self, index: usize) {
        if index < self.scroll {
            self.scroll = index;
        }

        if index >= self.scroll + VISIBLE_ROWS {
            self.scroll = index + 1 - VISIBLE_ROWS;
        }
    }

    fn copy(&mut self, ctx: &egui::Context, state: &AppState) {
        if self.restore_receiver.is_some() {
            return;
        }

        let Some(entry) = self.selected(state) else {
            return;
        };

        let id = entry.id.clone();

        let (sender, receiver) = mpsc::channel();

        self.restore_receiver = Some(receiver);

        let ctx = ctx.clone();

        std::thread::spawn(move || {
            let result = clipboard::restore(&id);

            let _ = sender.send(result);

            ctx.request_repaint();
        });
    }

    fn pin(&mut self, ctx: &egui::Context, state: &AppState) {
        if self.receiver.is_some() {
            return;
        }

        let Some(entry) = self.selected(state) else {
            return;
        };

        let result = clipboard::toggle_pin(&entry.id);

        match result {
            Ok(pinned) => {
                self.notice = Some(
                    if pinned {
                        "Entry pinned"
                    } else {
                        "Entry unpinned"
                    }
                    .into(),
                );

                self.reload(ctx);
            }

            Err(error) => {
                self.notice = Some(error);
            }
        }
    }

    fn delete(&mut self, ctx: &egui::Context, state: &AppState) {
        if self.receiver.is_some() {
            return;
        }

        let Some(entry) = self.selected(state) else {
            return;
        };

        if entry.pinned {
            self.notice = Some("Unpin this entry before deleting".into());

            return;
        }

        match clipboard::delete(&entry.id) {
            Ok(()) => {
                self.notice = Some("Entry deleted".into());

                self.reload(ctx);
            }

            Err(error) => {
                self.notice = Some(error);
            }
        }
    }

    pub fn keyboard(&mut self, ctx: &egui::Context, state: &mut AppState) -> bool {
        let editing = ctx.input(|input| {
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

        if editing || self.receiver.is_some() {
            return false;
        }

        let down =
            ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown));

        let up =
            ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp));

        let enter =
            ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Enter));

        if down {
            state.select_next(self.matches.len());

            self.ensure_visible(state.selected_index);

            self.clear_confirm = false;
            self.notice = None;
        }

        if up {
            state.select_previous(self.matches.len());

            self.ensure_visible(state.selected_index);

            self.clear_confirm = false;
            self.notice = None;
        }

        if enter && !self.clear_confirm {
            self.copy(ctx, state);
        }

        if down || up || enter {
            ctx.request_repaint();
        }

        false
    }

    fn button(
        ui: &mut egui::Ui,
        painter: &egui::Painter,
        rect: Rect,
        id: &'static str,
        label: &str,
        color: Color32,
        enabled: bool,
    ) -> bool {
        let hitbox = rect.intersect(ui.clip_rect());

        if hitbox.width() <= 0.0 || hitbox.height() <= 0.0 {
            return false;
        }

        let response = ui.interact(hitbox, Id::new(id), Sense::click());

        painter.rect_filled(
            rect,
            CornerRadius::same(15),
            color.gamma_multiply(if response.hovered() && enabled {
                0.18
            } else {
                0.08
            }),
        );

        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(12.0),
            color.gamma_multiply(if enabled { 1.0 } else { 0.5 }),
        );

        if response.hovered() && enabled {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }

        response.clicked() && enabled
    }

    fn truncate(text: &str, limit: usize) -> String {
        if text.chars().count() <= limit {
            return text.into();
        }

        let mut text: String = text.chars().take(limit - 1).collect();

        text.push('…');

        text
    }

    fn icon(painter: &egui::Painter, center: egui::Pos2, image: bool, color: Color32) {
        let rect = Rect::from_center_size(center, vec2(32.0, 32.0));

        painter.rect_filled(rect, CornerRadius::same(8), color.gamma_multiply(0.10));

        let stroke = egui::Stroke::new(1.5_f32, color);

        let p = |x: f32, y: f32| center + vec2(x, y);

        if image {
            painter.rect_stroke(
                Rect::from_center_size(center, vec2(21.0, 18.0)),
                CornerRadius::same(3),
                stroke,
                egui::StrokeKind::Inside,
            );

            painter.circle_filled(p(-5.0, -3.0), 2.0, color);

            painter.add(egui::Shape::line(
                vec![
                    p(-9.0, 6.0),
                    p(-2.0, -1.0),
                    p(3.0, 4.0),
                    p(7.0, 0.0),
                    p(10.0, 4.0),
                ],
                stroke,
            ));
        } else {
            painter.rect_stroke(
                Rect::from_center_size(center, vec2(18.0, 22.0)),
                CornerRadius::same(3),
                stroke,
                egui::StrokeKind::Inside,
            );

            for y in [-5.0, 0.0, 5.0] {
                painter.line_segment([p(-5.0, y), p(5.0, y)], stroke);
            }
        }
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

        let painter = ui.painter().with_clip_rect(panel.intersect(ui.clip_rect()));

        let primary = palette.primary.gamma_multiply(alpha);
        let secondary = palette.secondary.gamma_multiply(alpha);

        let enabled = alpha > 0.85 && self.receiver.is_none();

        painter.line_segment(
            [
                pos2(split, panel.top() + 16.0),
                pos2(split, panel.bottom() - 16.0),
            ],
            egui::Stroke::new(1.0_f32, secondary.gamma_multiply(0.23)),
        );

        painter.text(
            pos2(panel.left() + 24.0, panel.top() + 22.0),
            Align2::LEFT_CENTER,
            format!("Clipboard · {}", self.entries.len()),
            FontId::proportional(14.0),
            secondary,
        );

        if Self::button(
            ui,
            &painter,
            Rect::from_center_size(pos2(split - 65.0, panel.top() + 22.0), vec2(108.0, 25.0)),
            "clipboard-clear",
            if self.clear_confirm {
                "Confirm Clear"
            } else {
                "Clear History"
            },
            secondary,
            enabled && !self.entries.is_empty(),
        ) {
            if self.clear_confirm {
                self.notice = Some(match clipboard::clear_unpinned() {
                    Ok(()) => "History cleared".into(),
                    Err(error) => error,
                });

                self.clear_confirm = false;

                self.reload(ui.ctx());
            } else {
                self.clear_confirm = true;

                self.notice = Some("Click again to clear unpinned entries".into());
            }
        }

        let list = Rect::from_min_max(
            pos2(panel.left() + 10.0, panel.top() + 42.0),
            pos2(split - 10.0, panel.bottom() - 24.0),
        );

        if self.matches.is_empty() {
            painter.text(
                list.center(),
                Align2::CENTER_CENTER,
                if self.receiver.is_some() {
                    "Loading clipboard…"
                } else if state.query.is_empty() {
                    "Copy something to get started"
                } else {
                    "No matching clipboard entries"
                },
                FontId::proportional(14.0),
                secondary,
            );
        }

        let pointer_inside = ui.ctx().input(|input| {
            input
                .pointer
                .hover_pos()
                .map(|p| list.contains(p))
                .unwrap_or(false)
        });

        if pointer_inside {
            let delta = ui.ctx().input(|input| input.smooth_scroll_delta.y);

            let max = self.matches.len().saturating_sub(VISIBLE_ROWS);

            if delta < -2.0 {
                self.scroll = (self.scroll + 1).min(max);
            } else if delta > 2.0 {
                self.scroll = self.scroll.saturating_sub(1);
            }
        }

        let list_painter = painter.with_clip_rect(list.intersect(ui.clip_rect()));

        let end = (self.scroll + VISIBLE_ROWS).min(self.matches.len());

        let mut copy_requested = false;

        for position in self.scroll..end {
            let entry = &self.entries[self.matches[position]];

            let row = Rect::from_min_size(
                pos2(
                    list.left(),
                    list.top() + (position - self.scroll) as f32 * ROW_HEIGHT,
                ),
                vec2(list.width(), ROW_HEIGHT - 4.0),
            );

            let hitbox = row.intersect(list).intersect(ui.clip_rect());

            if hitbox.width() <= 0.0 || hitbox.height() <= 0.0 {
                continue;
            }

            let response = ui.interact(
                hitbox,
                Id::new(("clipboard-entry", &entry.id)),
                Sense::click(),
            );

            if state.selected_index == position {
                let selected = if palette.dark {
                    Color32::from_rgba_unmultiplied(100, 150, 255, 65)
                } else {
                    Color32::from_rgba_unmultiplied(50, 100, 220, 35)
                };

                list_painter.rect_filled(
                    row,
                    CornerRadius::same(12),
                    selected.gamma_multiply(alpha),
                );
            } else if response.hovered() {
                list_painter.rect_filled(row, CornerRadius::same(12), primary.gamma_multiply(0.07));
            }

            Self::icon(
                &list_painter,
                pos2(row.left() + 27.0, row.center().y),
                entry.image,
                primary,
            );

            let text_painter = list_painter.with_clip_rect(Rect::from_min_max(
                pos2(row.left() + 55.0, row.top()),
                pos2(row.right() - 10.0, row.bottom()),
            ));

            text_painter.text(
                pos2(row.left() + 55.0, row.center().y - 7.0),
                Align2::LEFT_CENTER,
                Self::truncate(&entry.title, 38),
                FontId::proportional(15.0),
                primary,
            );

            let detail = format!(
                "{}{} · {}",
                if entry.pinned { "Pinned · " } else { "" },
                if entry.image { "Image" } else { "Text" },
                lucent_platform::files::format_size(entry.size),
            );

            text_painter.text(
                pos2(row.left() + 55.0, row.center().y + 12.0),
                Align2::LEFT_CENTER,
                detail,
                FontId::proportional(11.0),
                secondary,
            );

            if response.clicked() && enabled {
                state.selected_index = position;

                self.clear_confirm = false;
                self.notice = None;

                ui.ctx().memory_mut(|memory| {
                    memory.request_focus(Id::new("lucent-search"));
                });

                ui.ctx().request_repaint();
            }

            if response.double_clicked() && enabled {
                state.selected_index = position;
                copy_requested = true;
            }
        }

        let preview = Rect::from_min_max(
            pos2(split + 16.0, panel.top()),
            pos2(panel.right() - 16.0, panel.bottom()),
        );

        let preview_painter = painter.with_clip_rect(preview.intersect(ui.clip_rect()));

        if let Some(entry) = self.selected(state).cloned() {
            let content = Rect::from_min_max(
                pos2(preview.left() + 8.0, preview.top() + 20.0),
                pos2(preview.right() - 8.0, preview.top() + 260.0),
            );

            if entry.image {
                let file = FileEntry {
                    path: entry.path.clone(),
                    name: entry.title.clone(),
                    directory: false,

                    extension: entry
                        .path
                        .extension()
                        .and_then(|s| s.to_str())
                        .unwrap_or("png")
                        .into(),

                    size: entry.size,
                    modified: entry.modified,
                };

                self.preview
                    .draw(ui.ctx(), &preview_painter, &file, content, palette, alpha);
            } else {
                preview_painter.rect_filled(
                    content,
                    CornerRadius::same(12),
                    primary.gamma_multiply(0.045),
                );

                let inner = content.shrink(12.0);

                let text = entry.text.as_deref().unwrap_or_default();

                let text: String = text.chars().take(6000).collect();

                let text_painter = preview_painter.with_clip_rect(inner);

                let galley =
                    text_painter.layout(text, FontId::proportional(14.0), primary, inner.width());

                text_painter.galley(inner.min, galley, primary);
            }

            let x = preview.center().x;

            preview_painter.text(
                pos2(x, preview.top() + 283.0),
                Align2::CENTER_CENTER,
                if entry.image {
                    "Clipboard Image"
                } else {
                    "Clipboard Text"
                },
                FontId::proportional(18.0),
                primary,
            );

            preview_painter.text(
                pos2(x, preview.top() + 305.0),
                Align2::CENTER_CENTER,
                format!(
                    "{}{}",
                    lucent_platform::files::format_size(entry.size),
                    if entry.pinned { " · Pinned" } else { "" },
                ),
                FontId::proportional(12.0),
                secondary,
            );

            if Self::button(
                ui,
                &preview_painter,
                Rect::from_center_size(pos2(x, preview.bottom() - 76.0), vec2(170.0, 34.0)),
                "clipboard-copy",
                if self.restore_receiver.is_some() {
                    "Copying…"
                } else {
                    "Copy to Clipboard"
                },
                primary,
                enabled && self.restore_receiver.is_none(),
            ) {
                copy_requested = true;
            }

            if Self::button(
                ui,
                &preview_painter,
                Rect::from_center_size(pos2(x - 75.0, preview.bottom() - 35.0), vec2(142.0, 30.0)),
                "clipboard-pin",
                if entry.pinned { "Unpin" } else { "Pin Entry" },
                primary,
                enabled,
            ) {
                self.pin(ui.ctx(), state);
            }

            if Self::button(
                ui,
                &preview_painter,
                Rect::from_center_size(pos2(x + 75.0, preview.bottom() - 35.0), vec2(142.0, 30.0)),
                "clipboard-delete",
                "Delete",
                Color32::from_rgb(220, 110, 95).gamma_multiply(alpha),
                enabled && !entry.pinned,
            ) {
                self.delete(ui.ctx(), state);
            }
        }

        if copy_requested {
            self.copy(ui.ctx(), state);
        }

        painter.text(
            pos2(panel.left() + 24.0, panel.bottom() - 14.0),
            Align2::LEFT_CENTER,
            "↑ ↓ Navigate     ↵ Copy",
            FontId::proportional(11.0),
            secondary,
        );

        if let Some(notice) = &self.notice {
            painter.text(
                pos2(preview.center().x, preview.bottom() - 10.0),
                Align2::CENTER_CENTER,
                Self::truncate(notice, 48),
                FontId::proportional(11.0),
                secondary,
            );
        }

        false
    }
}
