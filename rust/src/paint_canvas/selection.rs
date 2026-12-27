use super::mask::{by_color, polygon, snap};
use super::*;
use std::sync::Arc;

pub const RECT: i32 = 8;
pub const ELLIPSE: i32 = 9;
pub const FREE: i32 = 10;
pub const POLYGON: i32 = 11;
pub const WAND: i32 = 12;
pub const SIMILAR: i32 = 13;
pub const PAINT_MASK: i32 = 14;
pub const QUICK: i32 = 15;
pub const MAGNETIC: i32 = 16;
pub const SELECT_NAMES: [&str; 9] = [
    "Rectangular Marquee   Shift+M",
    "Elliptical Marquee",
    "Freehand Lasso   Shift+L",
    "Polygonal Lasso",
    "Magic Wand   W",
    "Similar Colors",
    "Selection Brush",
    "Quick Selection",
    "Magnetic Lasso",
];

#[derive(Default)]
pub struct Selection {
    pub mask: Arc<Vec<u8>>,
    pub mode: u8,
    pub path: Vec<Vector2>,
    outline: Vec<(Vector2, Vector2)>,
    phase: f32,
    pub(super) full: bool,
}

impl PaintCanvas {
    pub fn set_selection(&mut self, mask: Arc<Vec<u8>>) {
        self.display_selection(mask);
        self.document
            .bind_mut()
            .record_selection(self.selection.mask.clone());
    }

    pub(super) fn display_selection(&mut self, mask: Arc<Vec<u8>>) {
        self.selection.path.clear();
        self.selection.outline.clear();
        self.selection.mask = if mask.contains(&1) {
            mask
        } else {
            Arc::default()
        };
        self.selection.full = self.has_selection() && !self.selection.mask.contains(&0);
        if self.has_selection() && !self.selection.full {
            let w = self.width as usize;
            let h = self.height as usize;
            let m = &self.selection.mask;
            let selected = |x: usize, y: usize| m[y * w + x] != 0;
            let mut edges = Vec::new();
            // Merge adjacent boundary edges into runs, including holes.
            for y in 0..=h {
                let mut start = None;
                for x in 0..=w {
                    let edge =
                        x < w && ((y > 0 && selected(x, y - 1)) != (y < h && selected(x, y)));
                    if edge {
                        start.get_or_insert(x);
                    } else if let Some(left) = start.take() {
                        edges.push((
                            Vector2::new(left as f32, y as f32),
                            Vector2::new(x as f32, y as f32),
                        ));
                    }
                }
            }
            for x in 0..=w {
                let mut start = None;
                for y in 0..=h {
                    let edge =
                        y < h && ((x > 0 && selected(x - 1, y)) != (x < w && selected(x, y)));
                    if edge {
                        start.get_or_insert(y);
                    } else if let Some(top) = start.take() {
                        edges.push((
                            Vector2::new(x as f32, top as f32),
                            Vector2::new(x as f32, y as f32),
                        ));
                    }
                }
            }
            self.selection.outline = edges;
        }
        self.base_mut().queue_redraw();
    }

    pub fn transfer_selected_pixels(&mut self, cut: bool) {
        if self.mask_paint {
            return;
        }
        self.finish_interaction();
        self.document
            .bind_mut()
            .transfer_selection(&self.selection.mask, cut);
        self.reload_document();
        self.emit_document_changed();
    }

    pub fn selection_command(&mut self, id: i32) {
        self.finish_interaction();
        let n = (self.width * self.height) as usize;
        let mask = match id {
            30 => vec![1; n],
            31 => Vec::new(),
            32 if self.selection.mask.is_empty() => vec![1; n],
            32 => self.selection.mask.iter().map(|v| 1 - v).collect(),
            _ => return,
        };
        self.set_selection(Arc::new(mask));
    }

    pub fn has_selection(&self) -> bool {
        !self.selection.mask.is_empty()
    }

    pub fn cancel_selection(&mut self) {
        if self.interaction == Interaction::Select || !self.selection.path.is_empty() {
            self.interaction = Interaction::None;
            self.selection.path.clear();
            self.base_mut().queue_redraw();
        } else {
            self.set_selection(Arc::default());
        }
    }

    pub fn finish_polygon(&mut self) {
        if self.tool == POLYGON && self.selection.path.len() >= 3 {
            self.apply_selection();
        }
    }

    pub(super) fn start_selection(&mut self, p: Vector2, event: &InputEventMouseButton) {
        if self.selection.path.is_empty() {
            self.selection.mode = event.is_shift_pressed() as u8 + 2 * event.is_alt_pressed() as u8;
        }
        let p = if self.tool == MAGNETIC {
            snap(
                &self.edit_rows(),
                p,
                (8. / self.view_scale).clamp(2., 24.) as i32,
            )
        } else {
            p
        };
        let path = &mut self.selection.path;
        if self.tool == POLYGON {
            if path.len() >= 3
                && (event.is_double_click() || path[0].distance_to(p) * self.view_scale <= 6.0)
            {
                self.apply_selection();
            } else {
                path.push(p);
            }
            return;
        }
        path.push(p);
        if self.tool == WAND {
            self.apply_selection();
        } else {
            self.interaction = Interaction::Select;
        }
    }

    pub(super) fn extend_selection(&mut self, p: Vector2) {
        let p = if self.tool == MAGNETIC {
            snap(
                &self.edit_rows(),
                p,
                (8. / self.view_scale).clamp(2., 24.) as i32,
            )
        } else {
            p
        };
        let path = &mut self.selection.path;
        if matches!(self.tool, RECT | ELLIPSE) {
            path.truncate(1);
        }
        if path.last().is_none_or(|a| a.distance_to(p) > 0.25) {
            path.push(p);
        }
    }

    fn shape(&self) -> Vec<Vector2> {
        let path = &self.selection.path;
        if path.len() < 2 {
            return path.clone();
        }
        let a = path[0];
        let b = path[1];
        match self.tool {
            RECT => vec![a, Vector2::new(b.x, a.y), b, Vector2::new(a.x, b.y)],
            ELLIPSE => (0..128)
                .map(|i| {
                    let t = i as f32 * std::f32::consts::TAU / 128.;
                    (a + b) * 0.5 + Vector2::new((b.x - a.x) * t.cos(), (b.y - a.y) * t.sin()) * 0.5
                })
                .collect(),
            _ => path.clone(),
        }
    }

    pub(super) fn apply_selection(&mut self) {
        let w = self.width as usize;
        let h = self.height as usize;
        let path = self.shape();
        if path.is_empty() {
            return;
        }
        if matches!(self.tool, WAND | QUICK) {
            let preview = Connected {
                rows: self.edit_rows(),
                original: self.selection.mask.clone(),
                mode: self.selection.mode,
                axis: self.axis,
                path,
                last: None,
            };
            self.show_tolerance(self.mouse_position, tolerance::Preview::Connected(preview));
            return;
        }
        let mut mask = vec![0; w * h];
        match self.tool {
            PAINT_MASK => {
                let radius = self.brush_size * 0.5;
                for (i, &b) in path.iter().enumerate() {
                    let a = path[i.saturating_sub(1)];
                    let ab = b - a;
                    for y in ((a.y.min(b.y) - radius) as usize)
                        ..(((a.y.max(b.y) + radius).ceil() as usize).min(h))
                    {
                        for x in ((a.x.min(b.x) - radius) as usize)
                            ..(((a.x.max(b.x) + radius).ceil() as usize).min(w))
                        {
                            let d = Vector2::new(x as f32 + 0.5, y as f32 + 0.5) - a;
                            let t = (d.dot(ab) / ab.length_squared().max(0.0001)).clamp(0., 1.);
                            if (d - ab * t).length_squared() <= radius * radius {
                                mask[y * w + x] = 1;
                            }
                        }
                    }
                }
            }
            _ => polygon(&mut mask, w, &path),
        }
        if let Some(a) = self.axis {
            a.mirror_mask(&mut mask, w);
        }
        super::mask::combine(&mut mask, &self.selection.mask, self.selection.mode);
        self.set_selection(Arc::new(mask));
    }

    pub(super) fn animate_selection(&mut self, delta: f64) {
        if self.has_selection() || !self.selection.path.is_empty() {
            self.selection.phase = (self.selection.phase + delta as f32 * 24.0) % 8.0;
            self.base_mut().queue_redraw();
        }
    }

    fn draw_ants(&mut self, segments: &[(Vector2, Vector2)]) {
        let phase = self.selection.phase;
        let mut black = Vec::new();
        let mut white = Vec::new();
        for &(a, b) in segments {
            let d = b - a;
            let length = d.length();
            if length <= 0.0 {
                continue;
            }
            let unit = d / length;
            let mut pos = 0.0_f32;
            // Screen-space pattern keeps the dashes small at any zoom.
            let origin = a.x + a.y + phase;
            while pos < length {
                let pattern = (origin + pos).rem_euclid(8.0);
                let is_white = pattern >= 4.0;
                let step = if is_white {
                    8.0 - pattern
                } else {
                    4.0 - pattern
                };
                let end = (pos + step.max(0.001)).min(length);
                if end <= pos {
                    break;
                }
                let target = if is_white { &mut white } else { &mut black };
                target.push(a + unit * pos);
                target.push(a + unit * end);
                pos = end;
            }
        }
        if !black.is_empty() {
            self.base_mut()
                .draw_multiline(&PackedVector2Array::from(black.as_slice()), BLACK);
        }
        if !white.is_empty() {
            self.base_mut()
                .draw_multiline(&PackedVector2Array::from(white.as_slice()), WHITE);
        }
    }

    pub(super) fn draw_selection(&mut self) {
        let segments: Vec<_> = if self.selection.full {
            let a = self.canvas_rect.position;
            let b = a + self.canvas_rect.size;
            let c = Vector2::new(b.x, a.y);
            let d = Vector2::new(a.x, b.y);
            vec![(a, c), (c, b), (d, b), (a, d)]
        } else {
            self.selection
                .outline
                .iter()
                .map(|&(a, b)| (self.screen_position(a), self.screen_position(b)))
                .collect()
        };
        self.draw_ants(&segments);
        if self.selection.path.is_empty() {
            return;
        }
        let mut path = self.shape();
        if self.tool == POLYGON {
            path.push(self.image_position(self.mouse_position));
        }
        if path.len() < 2 {
            return;
        }
        if self.tool != PAINT_MASK {
            path.push(path[0]);
        }
        for axis in [None, self.axis]
            .into_iter()
            .take(1 + usize::from(self.axis.is_some()))
        {
            let points: Vec<_> = path
                .iter()
                .map(|&p| self.screen_position(axis.map_or(p, |a| a.reflect(p))))
                .collect();
            let line = PackedVector2Array::from(points.as_slice());
            if self.tool == PAINT_MASK {
                let size = self.brush_size * self.view_scale;
                self.base_mut()
                    .draw_polyline_ex(&line, Color::from_rgba(0.2, 0.8, 1., 0.5))
                    .width(size.max(1.))
                    .done();
            } else {
                let segments: Vec<_> = points.windows(2).map(|p| (p[0], p[1])).collect();
                self.draw_ants(&segments);
            }
        }
    }
}

// Replay every seed against the original selection. A lower tolerance can
// split a previously connected region into several independent samples.
pub(super) struct Connected {
    rows: crate::fill_preview::Rows,
    pub original: Arc<Vec<u8>>,
    mode: u8,
    axis: Option<guides::Axis>,
    path: Vec<Vector2>,
    last: Option<f32>,
}

impl Connected {
    pub fn update(&mut self, tolerance: f32) -> Option<Arc<Vec<u8>>> {
        if self.last.replace(tolerance) == Some(tolerance) {
            return None;
        }
        let w = self.rows[0].len() / 4;
        let h = self.rows.len();
        let mut mask = vec![0; w * h];
        for (i, &b) in self.path.iter().enumerate() {
            let a = self.path[i.saturating_sub(1)];
            let steps = (a.distance_to(b).ceil() as usize).clamp(1, w + h);
            for j in 1..=steps {
                let p = a.lerp(b, j as f32 / steps as f32);
                let seed = (p.y as usize).min(h - 1) * w + (p.x as usize).min(w - 1);
                by_color(&self.rows, w, seed, tolerance, true, &mut mask);
            }
        }
        if let Some(axis) = self.axis {
            axis.mirror_mask(&mut mask, w);
        }
        super::mask::combine(&mut mask, &self.original, self.mode);
        Some(Arc::new(mask))
    }
}
