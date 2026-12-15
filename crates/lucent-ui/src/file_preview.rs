use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Rect, TextureHandle, TextureOptions, pos2, vec2,
};

use lucent_platform::{
    files::FileEntry,
    preview::{self, Preview},
};

use crate::theme::Palette;

use std::{
    collections::{HashMap, VecDeque},
    path::PathBuf,
    sync::mpsc::{self, Receiver},
};

const CACHE_LIMIT: usize = 16;

enum CachedPreview {
    Image(TextureHandle),
    Text(String),
    Details,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct PreviewKey {
    path: PathBuf,
    modified: u64,
    size: u64,
}

impl PreviewKey {
    fn new(file: &FileEntry) -> Self {
        Self {
            path: file.path.clone(),
            modified: file.modified,
            size: file.size,
        }
    }
}

pub struct FilePreview {
    cache: HashMap<PreviewKey, CachedPreview>,
    order: VecDeque<PreviewKey>,

    worker: Option<Receiver<(PreviewKey, Preview)>>,
}

impl FilePreview {
    pub fn new() -> Self {
        Self {
            cache: HashMap::new(),
            order: VecDeque::new(),
            worker: None,
        }
    }

    fn insert(&mut self, key: PreviewKey, preview: CachedPreview) {
        self.order.retain(|existing| existing != &key);

        self.order.push_back(key.clone());
        self.cache.insert(key, preview);

        while self.order.len() > CACHE_LIMIT {
            if let Some(oldest) = self.order.pop_front() {
                self.cache.remove(&oldest);
            }
        }
    }

    fn poll(&mut self, context: &egui::Context) {
        let Some(receiver) = &self.worker else {
            return;
        };

        match receiver.try_recv() {
            Ok((key, preview)) => {
                self.worker = None;

                let cached = match preview {
                    Preview::Image {
                        width,
                        height,
                        rgba,
                    } => {
                        let image =
                            egui::ColorImage::from_rgba_unmultiplied([width, height], &rgba);

                        CachedPreview::Image(context.load_texture(
                            "lucent-file-preview",
                            image,
                            TextureOptions::LINEAR,
                        ))
                    }

                    Preview::Text(text) => CachedPreview::Text(text),

                    Preview::Details => CachedPreview::Details,
                };

                self.insert(key, cached);
            }

            Err(mpsc::TryRecvError::Disconnected) => {
                self.worker = None;
            }

            Err(mpsc::TryRecvError::Empty) => {}
        }
    }

    fn request(&mut self, context: &egui::Context, file: &FileEntry) {
        self.poll(context);

        let key = PreviewKey::new(file);

        if self.cache.contains_key(&key) {
            self.order.retain(|existing| existing != &key);

            self.order.push_back(key);

            return;
        }

        if file.directory {
            self.insert(key, CachedPreview::Details);
            return;
        }

        if self.worker.is_some() {
            return;
        }

        let (sender, receiver) = mpsc::channel();

        let file = file.clone();
        let context = context.clone();

        std::thread::spawn(move || {
            let preview = preview::generate(&file);

            let _ = sender.send((key, preview));

            context.request_repaint();
        });

        self.worker = Some(receiver);
    }

    pub fn draw(
        &mut self,
        context: &egui::Context,
        painter: &egui::Painter,
        file: &FileEntry,
        rect: Rect,
        palette: &Palette,
        alpha: f32,
    ) {
        self.request(context, file);

        let painter = painter.with_clip_rect(rect);

        let primary = palette.primary.gamma_multiply(alpha);

        let secondary = palette.secondary.gamma_multiply(alpha);

        painter.rect_filled(rect, CornerRadius::same(12), primary.gamma_multiply(0.045));

        let key = PreviewKey::new(file);

        match self.cache.get(&key) {
            Some(CachedPreview::Image(texture)) => {
                let available = rect.shrink(8.0);

                let image_size = texture.size_vec2();

                let scale = (available.width() / image_size.x)
                    .min(available.height() / image_size.y)
                    .min(1.0);

                let destination = Rect::from_center_size(available.center(), image_size * scale);

                painter.image(
                    texture.id(),
                    destination,
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    Color32::WHITE.gamma_multiply(alpha),
                );
            }

            Some(CachedPreview::Text(text)) => {
                let text_rect = rect.shrink(12.0);

                let painter = painter.with_clip_rect(text_rect);

                let galley = painter.layout(
                    text.clone(),
                    FontId::monospace(11.0),
                    primary,
                    text_rect.width(),
                );

                painter.galley(text_rect.min, galley, primary);
            }

            Some(CachedPreview::Details) => {
                paint_file_icon(
                    &painter,
                    Rect::from_center_size(rect.center() - vec2(0.0, 14.0), vec2(76.0, 76.0)),
                    file,
                    primary,
                );

                painter.text(
                    rect.center() + vec2(0.0, 48.0),
                    Align2::CENTER_CENTER,
                    file.kind(),
                    FontId::proportional(13.0),
                    secondary,
                );
            }

            None => {
                painter.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    "Loading preview…",
                    FontId::proportional(13.0),
                    secondary,
                );
            }
        }
    }
}

pub fn paint_file_icon(painter: &egui::Painter, rect: Rect, file: &FileEntry, tint: Color32) {
    let center = rect.center();

    let w = rect.width();
    let h = rect.height();

    if file.directory {
        let body = Rect::from_center_size(center + vec2(0.0, h * 0.07), vec2(w * 0.94, h * 0.68));

        let tab = Rect::from_min_size(
            pos2(body.left(), body.top() - h * 0.13),
            vec2(w * 0.43, h * 0.24),
        );

        let color = Color32::from_rgb(90, 166, 234);

        painter.rect_filled(tab, CornerRadius::same(4), color);

        painter.rect_filled(body, CornerRadius::same(5), color);

        return;
    }

    let body = Rect::from_center_size(center, vec2(w * 0.72, h * 0.90));

    let color = match file.kind().as_str() {
        "PDF Document" => Color32::from_rgb(220, 78, 78),

        "Image" => Color32::from_rgb(65, 163, 139),

        "Video" => Color32::from_rgb(135, 99, 220),

        "Source Code" => Color32::from_rgb(83, 145, 220),

        "Archive" => Color32::from_rgb(190, 139, 61),

        _ => tint,
    };

    painter.rect_filled(body, CornerRadius::same(5), color.gamma_multiply(0.18));

    painter.rect_stroke(
        body,
        CornerRadius::same(5),
        egui::Stroke::new(1.0_f32, color.gamma_multiply(0.70)),
        egui::StrokeKind::Inside,
    );

    let extension: String = if file.extension.is_empty() {
        "FILE".into()
    } else {
        file.extension
            .chars()
            .take(4)
            .collect::<String>()
            .to_uppercase()
    };

    painter.text(
        body.center(),
        Align2::CENTER_CENTER,
        extension,
        FontId::proportional((w * 0.23).clamp(8.0, 16.0)),
        color,
    );
}
