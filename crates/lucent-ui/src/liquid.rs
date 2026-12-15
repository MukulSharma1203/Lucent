use eframe::egui::{self, Color32, Mesh, Pos2, Rect, Shape, pos2};

use crate::theme::Palette;

use std::{cell::RefCell, sync::Arc};

#[derive(Clone, Copy, PartialEq)]
pub enum LiquidShape {
    Circle { center: Pos2, radius: f32 },

    RoundedRect { rect: Rect, radius: f32 },
}

impl LiquidShape {
    #[inline]
    fn distance(&self, p: Pos2) -> f32 {
        match *self {
            Self::Circle { center, radius } => p.distance(center) - radius,

            Self::RoundedRect { rect, radius } => {
                let radius = radius.min(rect.width() * 0.5).min(rect.height() * 0.5);

                let center = rect.center();
                let half = rect.size() * 0.5;

                let x = (p.x - center.x).abs() - half.x + radius;

                let y = (p.y - center.y).abs() - half.y + radius;

                let ox = x.max(0.0);
                let oy = y.max(0.0);

                (ox * ox + oy * oy).sqrt() + x.max(y).min(0.0) - radius
            }
        }
    }

    fn bounds(&self) -> Rect {
        match *self {
            Self::Circle { center, radius } => {
                Rect::from_center_size(center, egui::vec2(radius * 2.0, radius * 2.0))
            }

            Self::RoundedRect { rect, .. } => rect,
        }
    }
}

#[inline]
fn smooth_union(a: f32, b: f32, k: f32) -> f32 {
    if k <= 0.001 || !b.is_finite() {
        return a.min(b);
    }

    let h = ((k - (a - b).abs()) / k).clamp(0.0, 1.0);

    a.min(b) - h * h * k * 0.25
}

#[derive(Clone, PartialEq)]
pub struct LiquidSurface {
    shapes: Vec<LiquidShape>,
    blending: f32,
}

struct CachedMesh {
    surface: LiquidSurface,
    bounds: Rect,
    pixels_per_point: f32,
    fill: Color32,
    border: Color32,
    mesh: Arc<Mesh>,
}

thread_local! {
    static MESH_CACHE: RefCell<Option<CachedMesh>> =
        const { RefCell::new(None) };
}

impl LiquidSurface {
    pub fn new(blending: f32) -> Self {
        Self {
            shapes: Vec::with_capacity(6),
            blending,
        }
    }

    pub fn add(&mut self, shape: LiquidShape) {
        self.shapes.push(shape);
    }

    fn envelope(&self) -> LiquidShape {
        let mut bounds = self.shapes[0].bounds();

        for shape in &self.shapes[1..] {
            bounds = bounds.union(shape.bounds());
        }

        let radius = match self.shapes[0] {
            LiquidShape::RoundedRect { radius, .. } => radius,

            LiquidShape::Circle { radius, .. } => radius,
        };

        LiquidShape::RoundedRect {
            rect: bounds,
            radius,
        }
    }

    #[inline]
    fn distance(&self, p: Pos2, envelope: &LiquidShape) -> f32 {
        let mut nearest = f32::INFINITY;
        let mut second = f32::INFINITY;

        for shape in &self.shapes {
            let d = shape.distance(p);

            if d < nearest {
                second = nearest;
                nearest = d;
            } else if d < second {
                second = d;
            }
        }

        smooth_union(nearest, second, self.blending).max(envelope.distance(p))
    }

    #[inline]
    fn edge_color(distance: f32, pixels_per_point: f32, fill: Color32, border: Color32) -> Color32 {
        let physical_distance = distance * pixels_per_point;

        let coverage = (0.5 - physical_distance).clamp(0.0, 1.0);

        if coverage <= 0.0 {
            return Color32::TRANSPARENT;
        }

        let inner = (physical_distance + 0.8 * pixels_per_point + 0.5).clamp(0.0, 1.0);

        let border_strength = border.a() as f32 / 255.0 * inner;

        let inverse = 1.0 - border_strength;

        let alpha = (fill.a() as f32 * inverse + 255.0 * border_strength) * coverage;

        let red = (fill.r() as f32 * inverse + 255.0 * border_strength) * coverage;

        let green = (fill.g() as f32 * inverse + 255.0 * border_strength) * coverage;

        let blue = (fill.b() as f32 * inverse + 255.0 * border_strength) * coverage;

        Color32::from_rgba_premultiplied(
            red.round().clamp(0.0, 255.0) as u8,
            green.round().clamp(0.0, 255.0) as u8,
            blue.round().clamp(0.0, 255.0) as u8,
            alpha.round().clamp(0.0, 255.0) as u8,
        )
    }

    fn add_solid_quad(mesh: &mut Mesh, rect: Rect, color: Color32) {
        let index = mesh.vertices.len() as u32;

        mesh.colored_vertex(rect.left_top(), color);
        mesh.colored_vertex(rect.right_top(), color);
        mesh.colored_vertex(rect.left_bottom(), color);
        mesh.colored_vertex(rect.right_bottom(), color);

        mesh.add_triangle(index, index + 1, index + 2);

        mesh.add_triangle(index + 1, index + 3, index + 2);
    }

    fn paint_edge_tile(
        &self,
        mesh: &mut Mesh,
        tile: Rect,
        columns: usize,
        rows: usize,
        pixels_per_point: f32,
        fill: Color32,
        border: Color32,
        envelope: &LiquidShape,
    ) {
        let dx = tile.width() / columns as f32;
        let dy = tile.height() / rows as f32;

        let stride = columns + 1;

        let base_index = mesh.vertices.len() as u32;

        for row in 0..=rows {
            let y = tile.top() + row as f32 * dy;

            for column in 0..=columns {
                let x = tile.left() + column as f32 * dx;

                let position = pos2(x, y);

                let distance = self.distance(position, envelope);

                let color = Self::edge_color(distance, pixels_per_point, fill, border);

                mesh.colored_vertex(position, color);
            }
        }

        for row in 0..rows {
            for column in 0..columns {
                let a = base_index + (row * stride + column) as u32;

                let b = a + 1;
                let c = a + stride as u32;
                let d = c + 1;

                if mesh.vertices[a as usize].color.a() == 0
                    && mesh.vertices[b as usize].color.a() == 0
                    && mesh.vertices[c as usize].color.a() == 0
                    && mesh.vertices[d as usize].color.a() == 0
                {
                    continue;
                }

                mesh.add_triangle(a, b, c);
                mesh.add_triangle(b, d, c);
            }
        }
    }

    fn build_mesh(
        &self,
        bounds: Rect,
        pixels_per_point: f32,
        fill: Color32,
        border: Color32,
    ) -> Mesh {
        let envelope = self.envelope();

        let ppp = pixels_per_point.max(0.5);

        let bounds = bounds.intersect(envelope.bounds().expand(2.0 / ppp));

        if bounds.width() <= 0.0 || bounds.height() <= 0.0 {
            return Mesh::default();
        }

        let step = 0.5_f32 / ppp;

        let columns = (bounds.width() / step).ceil() as usize;

        let rows = (bounds.height() / step).ceil() as usize;

        let dx = bounds.width() / columns as f32;

        let dy = bounds.height() / rows as f32;

        let tile_cells = 16_usize;

        let edge_margin = 1.0_f32 + 1.5_f32 / ppp;

        let mut mesh = Mesh::default();

        for row in (0..rows).step_by(tile_cells) {
            let end_row = (row + tile_cells).min(rows);

            for column in (0..columns).step_by(tile_cells) {
                let end_column = (column + tile_cells).min(columns);

                let tile = Rect::from_min_max(
                    pos2(
                        bounds.left() + column as f32 * dx,
                        bounds.top() + row as f32 * dy,
                    ),
                    pos2(
                        bounds.left() + end_column as f32 * dx,
                        bounds.top() + end_row as f32 * dy,
                    ),
                );

                let center_distance = self.distance(tile.center(), &envelope);

                let half_diagonal = tile.size().length() * 0.5;

                if center_distance - half_diagonal > edge_margin {
                    continue;
                }

                if center_distance + half_diagonal < -edge_margin {
                    Self::add_solid_quad(&mut mesh, tile, fill);

                    continue;
                }

                self.paint_edge_tile(
                    &mut mesh,
                    tile,
                    end_column - column,
                    end_row - row,
                    ppp,
                    fill,
                    border,
                    &envelope,
                );
            }
        }

        mesh
    }

    pub fn paint(
        &self,
        painter: &egui::Painter,
        bounds: Rect,
        pixels_per_point: f32,
        palette: &Palette,
        opacity: u8,
    ) {
        if self.shapes.is_empty() || bounds.width() <= 0.0 || bounds.height() <= 0.0 {
            return;
        }

        let fill = palette.fill(opacity);
        let border = palette.border;

        let mesh = MESH_CACHE.with(|cache| {
            let mut cache = cache.borrow_mut();

            if let Some(previous) = cache.as_ref() {
                if previous.surface == *self
                    && previous.bounds == bounds
                    && previous.pixels_per_point == pixels_per_point
                    && previous.fill == fill
                    && previous.border == border
                {
                    return Arc::clone(&previous.mesh);
                }
            }

            let mesh = Arc::new(self.build_mesh(bounds, pixels_per_point, fill, border));

            *cache = Some(CachedMesh {
                surface: self.clone(),
                bounds,
                pixels_per_point,
                fill,
                border,
                mesh: Arc::clone(&mesh),
            });

            mesh
        });

        if !mesh.indices.is_empty() {
            painter.add(Shape::Mesh(mesh));
        }
    }

    pub fn blur_region(&self, bounds: Rect) -> Vec<[i32; 4]> {
        if self.shapes.is_empty() {
            return Vec::new();
        }

        let envelope = self.envelope();

        let region_bounds = envelope.bounds().intersect(bounds);

        if region_bounds.width() <= 0.0 || region_bounds.height() <= 0.0 {
            return Vec::new();
        }

        let left = region_bounds.left().floor() as i32;

        let right = region_bounds.right().ceil() as i32;

        let top = region_bounds.top().floor() as i32;

        let bottom = region_bounds.bottom().ceil() as i32;

        let inset = 1.0_f32;

        let mut rectangles = Vec::with_capacity(128);

        let mut previous_runs: Vec<(i32, i32)> = Vec::with_capacity(5);

        let mut runs: Vec<(i32, i32)> = Vec::with_capacity(5);

        let mut group_start = top;

        for y in top..bottom {
            runs.clear();

            let mut x = left;
            let mut start = None;

            while x < right {
                let p = pos2(x as f32 + 0.5, y as f32 + 0.5);

                let d = self.distance(p, &envelope) + inset;

                let inside = d <= 0.0;

                if inside {
                    if start.is_none() {
                        start = Some(x);
                    }
                } else if let Some(begin) = start.take() {
                    runs.push((begin, x));
                }

                let step = (d.abs().floor() as i32).clamp(1, 64);

                x = (x + step).min(right);
            }

            if let Some(begin) = start.take() {
                runs.push((begin, right));
            }

            if runs != previous_runs {
                let height = y - group_start;

                if height > 0 {
                    for &(x1, x2) in &previous_runs {
                        rectangles.push([x1, group_start, x2 - x1, height]);
                    }
                }

                std::mem::swap(&mut runs, &mut previous_runs);

                group_start = y;
            }
        }

        let height = bottom - group_start;

        if height > 0 {
            for &(x1, x2) in &previous_runs {
                rectangles.push([x1, group_start, x2 - x1, height]);
            }
        }

        rectangles
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_pill_has_valid_distance() {
        let mut surface = LiquidSurface::new(32.0);

        surface.add(LiquidShape::RoundedRect {
            rect: Rect::from_min_max(pos2(0.0, 0.0), pos2(200.0, 64.0)),
            radius: 32.0,
        });

        let envelope = surface.envelope();

        assert!(surface.distance(pos2(100.0, 32.0), &envelope,) < 0.0);

        assert!(surface.distance(pos2(100.0, -10.0), &envelope,) > 0.0);
    }

    #[test]
    fn merged_shapes_do_not_exceed_envelope() {
        let mut surface = LiquidSurface::new(32.0);

        surface.add(LiquidShape::RoundedRect {
            rect: Rect::from_min_max(pos2(0.0, 0.0), pos2(200.0, 64.0)),
            radius: 32.0,
        });

        for _ in 0..4 {
            surface.add(LiquidShape::Circle {
                center: pos2(168.0, 32.0),
                radius: 30.0,
            });
        }

        let envelope = surface.envelope();

        assert!(surface.distance(pos2(168.0, -1.0), &envelope,) > 0.0);

        assert!(surface.distance(pos2(168.0, 65.0), &envelope,) > 0.0);
    }

    #[test]
    fn blur_regions_have_positive_dimensions() {
        let mut surface = LiquidSurface::new(0.0);

        let bounds = Rect::from_min_max(pos2(0.0, 0.0), pos2(200.0, 64.0));

        surface.add(LiquidShape::RoundedRect {
            rect: bounds,
            radius: 32.0,
        });

        let regions = surface.blur_region(bounds);

        assert!(!regions.is_empty());

        for [x, y, width, height] in regions {
            assert!(width > 0);
            assert!(height > 0);
            assert!(x >= 0);
            assert!(y >= 0);
            assert!(x + width <= 200);
            assert!(y + height <= 64);
        }
    }
}
