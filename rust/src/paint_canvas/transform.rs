use super::*;
use crate::fill_preview::Rows;
use crate::paint_document::{PoseKey, REST};
use godot::classes::control::CursorShape;
use std::sync::Arc;

use super::transform_math::{Grab, Pose};
pub(super) struct Transform {
    mask_only: bool,
    shape: bool,
    initial: PoseKey,
    flip: Vector2,
    grab_flip: Vector2,
    grouped: bool,
    quad: Option<[Vector2; 4]>,
    original: Pose,
    pose: Pose,
    grab: Option<Grab>,
    grab_quad: Option<[Vector2; 4]>,
    blended: bool,
    parts: Vec<(usize, Rows, Rows)>,
    offset: Vector2i,
    preview: Vec<(Gd<ImageTexture>, f32, bool)>,
}

fn quad_handle(q: [Vector2; 4], i: usize) -> Vector2 {
    let a = q[i / 2];
    if i % 2 == 0 {
        a
    } else {
        a.lerp(q[(i / 2 + 1) % 4], 0.5)
    }
}
fn hit_quad(q: [Vector2; 4], p: Vector2, scale: f32) -> Option<usize> {
    (0..8)
        .map(|i| (i, quad_handle(q, i).distance_to(p) * scale))
        .filter(|(_, d)| *d < 12.)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

fn texture(w: i32, h: i32, data: &PackedByteArray) -> Option<Gd<ImageTexture>> {
    let mut image = Image::create_from_data(w, h, false, Format::RGBA8, data)?;
    image.generate_mipmaps();
    ImageTexture::create_from_image(&image)
}

// Reflections change source corner order, while handles stay clockwise.
fn corner_index(i: usize, flip: Vector2) -> usize {
    i ^ (if flip.x < 0. { 1 } else { 0 }) ^ (if flip.y < 0. { 3 } else { 0 })
}
impl Transform {
    fn key(&self) -> PoseKey {
        let mut k = REST;
        let delta = self.pose.center - self.original.center;
        let scale = self.pose.size / self.original.size * self.flip;
        k[..5].copy_from_slice(&[delta.x, delta.y, scale.x, scale.y, self.pose.angle]);
        if let Some(q) = self.quad {
            for (i, p) in q.iter().enumerate() {
                let d = (*p - self.pose.handle(2 * i)).rotated(-self.pose.angle) / scale;
                let i = corner_index(i, self.flip);
                k[5 + i * 2] = d.x;
                k[6 + i * 2] = d.y;
            }
        }
        k
    }
}
impl PaintCanvas {
    pub fn begin_transform(&mut self) {
        self.finish_interaction();
        self.selection.path.clear();
        let doc = self.document.bind();
        let w = self.width as usize;
        let h = self.height as usize;
        let mask = &self.selection.mask;
        let mut left = w;
        let mut right = 0;
        let mut top = h;
        let mut bottom = 0;
        let whole = mask.is_empty() || self.selection.full;
        let selected = doc.selected_layer() as usize;
        let mask_only = self.mask_paint
            && (doc.mask_flags(selected) & 4 != 0 || !whole || doc.folder(selected));
        let targets: Vec<_> = if mask_only {
            vec![(selected, doc.mask_surface(), 1.)]
        } else {
            doc.stack().filter(|(i, _, _)| doc.targeted(*i)).collect()
        };
        let shape =
            !mask_only && targets.len() == 1 && targets[0].0 == selected && doc.is_shape(selected);
        let retained = !mask_only
            && targets
                .iter()
                .any(|(i, _, _)| doc.motion(*i).0.is_some() || doc.is_shape(*i));
        let grouped = retained && targets.len() > 1;
        let mut initial = REST;
        let mut bounds: Option<Rect2> = None;
        for (i, pixels, _) in &targets {
            if !shape && !mask_only && !whole && (retained || doc.artwork_source(*i).is_some()) {
                return;
            }
            if retained {
                if grouped {
                    let r = doc.motion_bounds(*i);
                    bounds = Some(bounds.map_or(r, |b| b.merge(r)));
                } else {
                    (bounds, initial) = doc.motion(*i);
                    if bounds.is_none() {
                        bounds = Some(doc.motion_bounds(*i));
                    }
                }
                continue;
            }
            for (y, row) in pixels.iter().enumerate() {
                for (x, p) in row.chunks_exact(4).enumerate() {
                    if p[3] != 0 && (mask.is_empty() || mask[y * w + x] != 0) {
                        left = left.min(x);
                        right = right.max(x + 1);
                        top = top.min(y);
                        bottom = bottom.max(y + 1);
                    }
                }
            }
        }
        if !retained && left >= right {
            return;
        }
        if retained {
            left = 0;
            top = 0;
        }
        let sw = right - left;
        let sh = bottom - top;
        let mut preview = Vec::new();
        let mut parts = Vec::new();
        let blended = retained || mask_only || doc.needs_blend_preview();
        let mut start = 0;
        let backdrop = |a, b| {
            doc.static_stack(a, b)
                .and_then(|bytes| texture(self.width, self.height, &bytes))
        };
        for (i, pixels, opacity) in targets {
            if retained {
                // Preview uses the original source via the compositor, including off-canvas content.
                parts.push((i, pixels.clone(), pixels));
                continue;
            }
            let full = |rows: &Rows| {
                let bytes: Vec<_> = rows.iter().flat_map(|row| row.iter().copied()).collect();
                texture(
                    self.width,
                    self.height,
                    &PackedByteArray::from(bytes.as_slice()),
                )
            };
            if !blended && let Some(image) = backdrop(start, i) {
                preview.push((image, 1., false));
            }
            start = i + 1;
            let mut data = PackedByteArray::new();
            data.resize(sw * sh * 4);
            let mut source = Vec::with_capacity(sh);
            let mut cut = pixels.as_ref().clone();
            let empty: Arc<[u8]> = vec![0; w * 4].into();
            for y in top..bottom {
                let line = &mut data.as_mut_slice()[(y - top) * sw * 4..(y - top + 1) * sw * 4];
                line.copy_from_slice(&pixels[y][left * 4..right * 4]);
                if mask.is_empty() || self.selection.full {
                    cut[y] = empty.clone();
                } else {
                    let dst = Arc::make_mut(&mut cut[y]);
                    for x in left..right {
                        if mask[y * w + x] != 0 {
                            dst[x * 4..x * 4 + 4].fill(0);
                        } else {
                            line[(x - left) * 4..(x - left) * 4 + 4].fill(0);
                        }
                    }
                }
                source.push(Arc::<[u8]>::from(&*line));
            }
            let cut = Arc::new(cut);
            if !blended {
                let Some(tip) = texture(sw as i32, sh as i32, &data) else {
                    return;
                };
                drop(data);

                if !mask.is_empty() && !self.selection.full {
                    let Some(image) = full(&cut) else { return };
                    preview.push((image, opacity, false));
                }
                preview.push((tip, opacity, true));
            }
            parts.push((i, Arc::new(source), cut));
        }
        if !blended && let Some(image) = backdrop(start, doc.layer_count() as usize) {
            preview.push((image, 1., false));
        }
        let rect = bounds.unwrap_or(Rect2::from_components(
            left as f32,
            top as f32,
            sw as f32,
            sh as f32,
        ));
        let pose = Pose {
            center: rect.center(),
            size: rect.size,
            angle: 0.,
        };
        let original = pose;
        let scale = Vector2::new(initial[2], initial[3]);
        let pose = Pose {
            center: original.center + Vector2::new(initial[0], initial[1]),
            size: original.size * scale.abs(),
            angle: initial[4],
        };
        let flip = Vector2::new(scale.x.signum(), scale.y.signum());
        let quad = initial[5..].iter().any(|v| *v != 0.).then(|| {
            std::array::from_fn(|i| {
                let j = corner_index(i, flip);
                pose.handle(i * 2)
                    + (Vector2::new(initial[5 + j * 2], initial[6 + j * 2]) * scale)
                        .rotated(pose.angle)
            })
        });
        self.transform = Some(Transform {
            shape,
            mask_only,
            initial,
            flip,
            grab_flip: flip,
            grouped,
            quad,
            original,
            pose,
            grab: None,
            grab_quad: None,
            blended,
            parts,
            preview,
            offset: Vector2i::new(left as i32, top as i32),
        });
        drop(doc);
        self.base_mut().queue_redraw();
    }

    pub fn cancel_transform(&mut self) -> bool {
        let Some(t) = self.transform.take() else {
            return false;
        };
        if t.shape {
            self.document.bind_mut().cancel_action();
            self.reload_document();
            self.emit_document_changed();
        }
        self.base_mut().queue_redraw();
        true
    }

    pub(super) fn commit_transform(&mut self) {
        let Some(t) = self.transform.take() else {
            return;
        };
        let key = t.key();
        if key
            .iter()
            .zip(t.initial)
            .all(|(a, b)| (a - b).abs() < 0.00001)
        {
            if t.shape {
                self.document.bind_mut().commit_action();
                self.reload_document();
                self.emit_document_changed();
            }
            return;
        }
        let mut moved = Vec::new();
        if !t.mask_only && (t.shape || self.selection.mask.is_empty() || self.selection.full) {
            let rect = Rect2::new(t.original.center - t.original.size * 0.5, t.original.size);
            let mut doc = self.document.bind_mut();
            doc.begin_action();
            for (i, _, _) in &t.parts {
                let (r, k) = if t.grouped {
                    doc.group_motion(*i, rect, key)
                } else {
                    (rect, key)
                };
                if k.iter().any(|v| !v.is_finite() || v.abs() > 1e6) || k[2] == 0. || k[3] == 0. {
                    doc.cancel_action();
                    return;
                }
                doc.commit_geometry(*i, r, k);
            }
        } else {
            let (changes, mask) = self.transformed_rows(&t, true);
            moved = mask;
            let mut doc = self.document.bind_mut();
            doc.begin_action();
            for (i, out) in changes {
                if t.mask_only {
                    doc.replace_mask_rows(&out);
                } else {
                    doc.remember_warp(i);
                    doc.replace_rows(i, out);
                }
            }
        }
        let previous = self.document.bind().revision();
        self.document.bind_mut().commit_action();
        if !moved.is_empty() {
            self.display_selection(Arc::new(moved));
            let mut doc = self.document.bind_mut();
            if doc.revision() == previous {
                doc.record_selection(self.selection.mask.clone());
            } else {
                // The transform already recorded the pre-move selection with its pixels.
                doc.selection_mask = self.selection.mask.clone();
            }
        }
        self.reload_document();
        self.emit_document_changed();
    }

    fn transformed_rows(&self, t: &Transform, move_mask: bool) -> (Vec<(usize, Rows)>, Vec<u8>) {
        let w = self.width as usize;
        let h = self.height as usize;

        let pose = t.pose;
        let mask = &self.selection.mask;
        let mut moved = if mask.is_empty() || !move_mask {
            Vec::new()
        } else {
            vec![0; w * h]
        };
        let (sin, cos) = pose.angle.sin_cos();
        let half = Vector2::new(
            cos.abs() * pose.size.x + sin.abs() * pose.size.y,
            sin.abs() * pose.size.x + cos.abs() * pose.size.y,
        ) * 0.5;
        let min = pose.center - half;
        let max = pose.center + half;
        let (min, max) = if let Some(q) = t.quad {
            (
                q.into_iter()
                    .reduce(|a, b| Vector2::new(a.x.min(b.x), a.y.min(b.y)))
                    .unwrap(),
                q.into_iter()
                    .reduce(|a, b| Vector2::new(a.x.max(b.x), a.y.max(b.y)))
                    .unwrap(),
            )
        } else {
            (min, max)
        };
        let projection = t
            .quad
            .map(|q| inverse_quad(std::array::from_fn(|i| q[corner_index(i, t.flip)])));
        let factor = t.original.size / pose.size * t.flip;
        let mut changes = Vec::new();
        for (i, source, cut) in &t.parts {
            let mut out = cut.clone();
            let rows = Arc::make_mut(&mut out);
            for y in (min.y as usize)..(max.y.ceil() as usize).min(h) {
                let dst = Arc::make_mut(&mut rows[y]);
                for x in (min.x as usize)..(max.x.ceil() as usize).min(w) {
                    let dx = x as f32 + 0.5 - pose.center.x;
                    let dy = y as f32 + 0.5 - pose.center.y;
                    let src = Vector2::new(dx * cos + dy * sin, dy * cos - dx * sin) * factor
                        + t.original.size * 0.5;
                    let src = if let Some(project) = &projection {
                        project(Vector2::new(x as f32 + 0.5, y as f32 + 0.5)) * t.original.size
                    } else {
                        src
                    };
                    if !src.is_finite()
                        || src.x < 0.
                        || src.y < 0.
                        || src.x >= t.original.size.x
                        || src.y >= t.original.size.y
                    {
                        continue;
                    }
                    if !mask.is_empty() {
                        let index = (src.y as usize + t.offset.y as usize) * w
                            + src.x as usize
                            + t.offset.x as usize;
                        if mask[index] == 0 {
                            continue;
                        }
                        if move_mask {
                            moved[y * w + x] = 1;
                        }
                    }
                    let rgba = warp::sample(source, src - Vector2::splat(0.5));
                    if rgba[3] == 0 {
                        continue;
                    }
                    let pixel = &mut dst[x * 4..x * 4 + 4];
                    if rgba[3] == 255 || pixel[3] == 0 {
                        pixel.copy_from_slice(&rgba);
                    } else {
                        crate::paint_surface::composite_pixel(
                            pixel,
                            [
                                rgba[0] as f32 / 255.,
                                rgba[1] as f32 / 255.,
                                rgba[2] as f32 / 255.,
                            ],
                            rgba[3] as f32 / 255.,
                        );
                    }
                }
            }
            changes.push((*i, out));
        }
        (changes, moved)
    }
    pub(super) fn transform_button(&mut self, event: &InputEventMouseButton) {
        let p = self.image_position(event.get_position());
        let t = self.transform.as_mut().unwrap();
        if event.is_pressed() {
            t.grab_flip = t.flip;
            if event.is_double_click() {
                self.finish_interaction();
                return;
            }
            if event.is_ctrl_pressed() || t.quad.is_some() {
                let q = t
                    .quad
                    .unwrap_or_else(|| [0, 2, 4, 6].map(|i| t.pose.handle(i)));
                if let Some(i) = hit_quad(q, p, self.view_scale) {
                    t.grab_quad = (i % 2 == 1 || event.is_shift_pressed()).then_some(q);
                    t.quad = Some(q);
                    t.blended = true;
                    t.preview.clear();
                    t.grab = Some(Grab {
                        pose: t.pose,
                        point: p,
                        handle: i,
                    });
                } else if t.quad.is_some() {
                    t.grab_quad = Some(q);
                    let inside = (0..4).all(|i| (q[(i + 1) % 4] - q[i]).cross(p - q[i]) >= 0.);
                    t.grab = Some(Grab {
                        pose: t.pose,
                        point: p,
                        handle: if inside { 8 } else { 9 },
                    });
                }
                return;
            }
            t.grab = Some(Grab {
                pose: t.pose,
                point: p,
                handle: t.pose.hit(p, self.view_scale),
            });
        } else {
            t.grab = None;
            t.grab_quad = None;
        }
        self.base_mut().queue_redraw();
    }

    pub(super) fn transform_motion(&mut self, event: &InputEventMouseMotion) {
        let p = self.image_position(event.get_position());
        let t = self.transform.as_mut().unwrap();
        if let Some(grab) = t.grab {
            if t.blended {
                t.preview.clear();
            }
            if let Some(mut q) = t.quad {
                if grab.handle < 8 && grab.handle % 2 == 1 {
                    let start = t.grab_quad.unwrap();
                    let a = grab.handle / 2;
                    let b = (a + 1) % 4;
                    let axis = (start[b] - start[a]).normalized();
                    let delta = axis * (p - grab.point).dot(axis);
                    q[a] = start[a] + delta;
                    q[b] = start[b] + delta;
                } else if let Some(start) = t.grab_quad {
                    // A projected layer can still move, rotate and scale as one object.
                    let next = if grab.handle < 8 {
                        let mut next = grab.pose;
                        let radius = grab.point.distance_to(next.center).max(0.001);
                        next.size *= (p.distance_to(next.center) / radius)
                            .max(1. / next.size.x.min(next.size.y));
                        next
                    } else {
                        grab.update(p, event.is_shift_pressed(), false)
                    };
                    t.quad = Some(start.map(|v| {
                        next.center
                            + (grab.pose.local(v) * next.size / grab.pose.size).rotated(next.angle)
                    }));
                    t.pose = next;
                    self.base_mut().queue_redraw();
                    return;
                } else {
                    q[grab.handle / 2] = p;
                }
                if (0..4).all(|i| {
                    (q[(i + 1) % 4] - q[i]).cross(q[(i + 2) % 4] - q[(i + 1) % 4]) > 0.0001
                }) {
                    t.quad = Some(q)
                }
            } else {
                t.pose = grab.update(p, event.is_shift_pressed(), event.is_alt_pressed());
                if matches!(grab.handle, 1 | 3 | 5 | 7) {
                    let axis = (grab.pose.handle(grab.handle) - grab.pose.center).normalized();
                    let length = if grab.handle % 4 == 1 {
                        grab.pose.size.y
                    } else {
                        grab.pose.size.x
                    };
                    let extension =
                        (p - grab.point).dot(axis) * if event.is_alt_pressed() { 2. } else { 1. };
                    let signed = length + extension;
                    t.flip = t.grab_flip;
                    if signed < 0. {
                        if grab.handle % 4 == 1 {
                            t.flip.y *= -1.;
                            t.pose.size.y = (-signed).max(1.);
                        } else {
                            t.flip.x *= -1.;
                            t.pose.size.x = (-signed).max(1.);
                        }
                        if !event.is_alt_pressed() {
                            t.pose.center = grab.pose.center + axis * extension * 0.5;
                        }
                    }
                }
            }
            self.base_mut().queue_redraw();
        }
    }

    pub(super) fn transform_cursor(&self) -> CursorShape {
        let t = self.transform.as_ref().unwrap();
        let handle = t.grab.map_or_else(
            || {
                let p = self.image_position(self.mouse_position);
                if let Some(q) = t.quad {
                    hit_quad(q, p, self.view_scale).unwrap_or(8)
                } else {
                    t.pose.hit(p, self.view_scale)
                }
            },
            |g| g.handle,
        );
        let handle = if self.mirrored && handle < 8 {
            (10 - handle) % 8
        } else {
            handle
        };
        match handle {
            0 | 4 => CursorShape::FDIAGSIZE,
            2 | 6 => CursorShape::BDIAGSIZE,
            1 | 5 => CursorShape::VSIZE,
            3 | 7 => CursorShape::HSIZE,
            8 => CursorShape::MOVE,
            _ => CursorShape::CROSS,
        }
    }

    pub(super) fn draw_transform(&mut self) {
        let t = self.transform.as_ref().unwrap();
        let pose = t.pose;
        let quad = t.quad;
        if t.blended && t.preview.is_empty() {
            let bytes = if !t.mask_only
                && (t.shape || self.selection.mask.is_empty() || self.selection.full)
            {
                let rect = Rect2::new(t.original.center - t.original.size * 0.5, t.original.size);
                self.document.bind().preview_motion(
                    t.parts.iter().map(|p| p.0),
                    rect,
                    t.key(),
                    t.grouped,
                    self.perspective_preview,
                )
            } else {
                let (changes, _) = self.transformed_rows(t, false);
                if t.mask_only {
                    self.document
                        .bind()
                        .preview_mask(&changes[0].1, self.mask_solo)
                } else {
                    self.document.bind().preview_composite(&changes)
                }
            };
            if let Some(image) = texture(self.width, self.height, &bytes) {
                self.transform
                    .as_mut()
                    .unwrap()
                    .preview
                    .push((image, 1., false));
            }
        }
        let reflection = self.transform.as_ref().unwrap().flip;
        let preview = self.transform.as_ref().unwrap().preview.clone();
        let canvas = self.canvas_rect;
        let center = self.screen_position(pose.center);
        let size = pose.size * self.view_scale;
        let flip = if self.mirrored { -1. } else { 1. };
        for (image, opacity, moving) in preview {
            let (origin, angle, extent) = if moving {
                (center, pose.angle * flip, size)
            } else {
                (canvas.center(), 0., canvas.size)
            };
            self.base_mut()
                .draw_set_transform_ex(origin)
                .rotation(angle)
                .scale(Vector2::new(flip, 1.) * if moving { reflection } else { Vector2::ONE })
                .done();
            self.base_mut()
                .draw_texture_rect_ex(&image, Rect2::new(-extent * 0.5, extent), false)
                .modulate(Color::from_rgba(1., 1., 1., opacity))
                .done();
        }
        self.base_mut().draw_set_transform(Vector2::ZERO);
        let mut points = Vec::new();
        for i in [0, 2, 4, 6, 0] {
            points.push(
                self.screen_position(quad.map_or_else(|| pose.handle(i), |q| quad_handle(q, i))),
            );
        }
        let line = PackedVector2Array::from(points.as_slice());
        self.base_mut()
            .draw_polyline_ex(&line, BLACK)
            .width(3.)
            .done();
        self.base_mut().draw_polyline(&line, WHITE);
        for i in 0..8 {
            let p =
                self.screen_position(quad.map_or_else(|| pose.handle(i), |q| quad_handle(q, i)));
            let rect = Rect2::new(p - Vector2::splat(4.), Vector2::splat(8.));
            self.base_mut().draw_rect(rect.grow(1.), BLACK);
            self.base_mut().draw_rect(rect, WHITE);
        }
        if quad.is_some() {
            return;
        }
        let top = self.screen_position(pose.handle(1));
        let knob = top + Vector2::new(0., -22.).rotated(pose.angle * flip);
        self.base_mut().draw_line(top, knob, WHITE);
        self.base_mut().draw_circle(knob, 5., BLACK);
        self.base_mut().draw_circle(knob, 3.5, WHITE);
    }
}

// Invert the homogeneous mapping of the unit square to a convex quadrilateral.
pub(crate) fn inverse_quad([a, b, c, d]: [Vector2; 4]) -> impl Fn(Vector2) -> Vector2 {
    let (x, y, z) = (b - c, d - c, a - b + c - d);
    let g = z.cross(y) / x.cross(y);
    let h = x.cross(z) / x.cross(y);
    let u = (b - a) * (1. + g);
    let v = (d - a) * (1. + h);
    move |p| {
        let p = p - a;
        let (s, t) = (p.cross(v), u.cross(p));
        Vector2::new(s, t) / (u.cross(v) - g * s - h * t)
    }
}

#[godot_api(secondary)]
impl PaintCanvas {
    #[func]
    fn flip_transform(&mut self, horizontal: bool) {
        if let Some(t) = &mut self.transform {
            let axis = if horizontal {
                Vector2::new(-1., 1.)
            } else {
                Vector2::new(1., -1.)
            };
            t.flip *= axis;
            if let Some(q) = t.quad {
                t.quad = Some(std::array::from_fn(|i| {
                    t.pose.center
                        + (t.pose.local(q[corner_index(i, axis)]) * axis).rotated(t.pose.angle)
                }));
            }
            t.grab = None;
            t.grab_quad = None;
            if t.blended {
                t.preview.clear();
            }
            self.base_mut().queue_redraw();
        }
    }
    #[func]
    fn reset_perspective(&mut self) {
        if let Some(t) = &mut self.transform {
            t.quad = None;
            t.grab = None;
            t.grab_quad = None;
            if t.blended {
                t.preview.clear();
            }
            self.base_mut().queue_redraw();
        }
    }
    #[func]
    fn set_perspective_preview(&mut self, enabled: bool) {
        self.perspective_preview = enabled;
        if let Some(t) = &mut self.transform
            && t.blended
        {
            t.preview.clear();
        }
        self.invalidate_all();
        self.base_mut().queue_redraw();
    }
    #[func]
    fn end_transform(&mut self, apply: bool) {
        if apply {
            self.commit_transform()
        } else {
            self.cancel_transform();
        }
    }
}

#[godot_api(secondary)]
impl PaintCanvas {
    #[func]
    fn new_shape(&mut self, name: GString, source: GString, pixels: PackedByteArray) {
        self.finish_interaction();
        self.mask_paint = false;
        self.mask_solo = false;
        if !self.document.bind_mut().stage_shape(
            Some(name.to_string()),
            source.to_string(),
            pixels,
            false,
        ) {
            return;
        }
        self.begin_transform();
        if !self.transforming_shape() {
            self.document.bind_mut().cancel_action();
            self.reload_document();
        }
        self.emit_document_changed();
    }
    #[func]
    fn transforming_shape(&self) -> bool {
        self.transform.as_ref().is_some_and(|t| t.shape)
    }
    #[func]
    fn preview_shape(&mut self, source: GString, pixels: PackedByteArray, retro: bool) {
        let Some(t) = self.transform.as_mut().filter(|t| t.shape) else {
            return;
        };
        if self
            .document
            .bind_mut()
            .stage_shape(None, source.to_string(), pixels, retro)
        {
            t.preview.clear();
            self.base_mut().queue_redraw();
        }
    }
    #[func]
    fn shape_point(&self, p: Vector2, inverse: bool) -> Vector2 {
        let Some(t) = self.transform.as_ref().filter(|t| t.shape) else {
            return p;
        };
        let r = Rect2::new(t.original.center - t.original.size * 0.5, t.original.size);
        let q = crate::paint_document::shape_corners(r, t.key());
        if inverse {
            r.position + inverse_quad(q)(p) * r.size
        } else {
            crate::paint_document::shape_project(r, q, p)
        }
    }
}
