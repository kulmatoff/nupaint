const PARTICLE_SOURCE: i32 = -4;
use super::*;

// Both passes operate in document pixels, before layer opacity and blending.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub(super) struct Effects {
    pub block: usize,
    pub sharp: bool,
    pub threshold: usize,
    pub radius: usize,
    pub placement: usize,
    pub rgba: [u8; 4],
}

impl Effects {
    pub fn enabled(self) -> bool {
        self.block > 0 || self.radius > 0
    }
    fn reach(self) -> usize {
        self.block.saturating_sub(1) + self.radius
    }

    // Request complete blocks and enough neighbors for a seamless tile edge.
    fn render(
        self,
        area: Area,
        size: (usize, usize),
        read: impl FnOnce(Area) -> Vec<u8>,
    ) -> Vec<u8> {
        if !self.enabled() {
            return read(area);
        }
        let (x, y, right, bottom) = area;
        let b = self.block.max(1);
        let r = self.radius;
        let x0 = x.saturating_sub(r) / b * b;
        let y0 = y.saturating_sub(r) / b * b;
        let x1 = ((right + r).div_ceil(b) * b).min(size.0);
        let y1 = ((bottom + r).div_ceil(b) * b).min(size.1);
        let (w, h) = (x1 - x0, y1 - y0);
        let mut data = read((x0, y0, x1, y1));
        if self.block > 0 {
            pixelize(&mut data, w, h, b, self.sharp.then_some(self.threshold));
        }
        if r > 0 {
            self.outline(&mut data, w, h);
        }
        let mut result = Vec::with_capacity((right - x) * (bottom - y) * 4);
        for j in y - y0..bottom - y0 {
            result.extend_from_slice(&data[(j * w + x - x0) * 4..(j * w + right - x0) * 4]);
        }
        result
    }

    pub(super) fn outline(self, data: &mut [u8], w: usize, h: usize) {
        self.directional(data, w, h, 511, 0);
    }
    pub(super) fn directional(self, data: &mut [u8], w: usize, h: usize, mask: usize, blur: usize) {
        // Chamfer distances to the opposite side of the alpha boundary.
        // Padding outside the canvas counts as transparent for inner strokes.
        let stride = w + 2;
        let mut inside = vec![false; stride * (h + 2)];
        let mut dist = vec![u16::MAX / 2; inside.len()];
        for (i, p) in data.chunks_exact(4).enumerate() {
            inside[(i / w + 1) * stride + i % w + 1] = p[3] != 0;
        }
        for reverse in [false, true] {
            let step = if reverse { -1isize } else { 1 };
            for j in 0..w * h {
                let k = if reverse { w * h - 1 - j } else { j };
                let i = (k / w + 1) * stride + k % w + 1;
                let prev = i.wrapping_add_signed(-step * stride as isize);
                for (n, cost) in [
                    (i.wrapping_add_signed(-step), 10),
                    (prev, 10),
                    (prev - 1, 14),
                    (prev + 1, 14),
                ] {
                    let direction = if n == prev - 1 {
                        if reverse { 6 } else { 0 }
                    } else if n == prev + 1 {
                        if reverse { 8 } else { 2 }
                    } else if n == prev {
                        if reverse { 7 } else { 1 }
                    } else if reverse {
                        5
                    } else {
                        3
                    };
                    if mask & (1 << (8 - direction)) == 0 {
                        continue;
                    }
                    let cost = if mask == 511 { cost } else { 10 };
                    let d = if inside[n] != inside[i] { 0 } else { dist[n] };
                    dist[i] = dist[i].min(d + cost);
                }
            }
        }
        let [red, green, blue, a] = self.rgba;
        let rgb = [red, green, blue].map(|v| v as f32 / 255.);
        for (k, p) in data.chunks_exact_mut(4).enumerate() {
            let i = (k / w + 1) * stride + k % w + 1;
            let thickness = match (self.placement, inside[i]) {
                (0, false) | (1, true) => self.radius,
                (2, false) => self.radius.div_ceil(2),
                (2, true) => self.radius / 2,
                _ => 0,
            };
            if thickness > 0 && dist[i] as usize <= (thickness + blur) * 10 {
                let fade = 1.
                    - (dist[i] as usize).saturating_sub(thickness * 10) as f32
                        / ((blur + 1) * 10) as f32;
                let alpha = p[3];
                composite_pixel(p, rgb, fade * a as f32 / 255.);
                if inside[i] {
                    p[3] = alpha;
                }
            }
        }
    }
}

type Area = (usize, usize, usize, usize);
fn rect((x, y, x1, y1): Area) -> Rect2i {
    Rect2i::new(
        Vector2i::new(x as i32, y as i32),
        Vector2i::new((x1 - x) as i32, (y1 - y) as i32),
    )
}

pub(super) fn pixelize(data: &mut [u8], w: usize, h: usize, b: usize, threshold: Option<usize>) {
    let workers = (w * h / 65536)
        .clamp(1, 8)
        .min(std::thread::available_parallelism().map_or(1, usize::from));
    if workers > 1 && h > b {
        // Split only on whole block boundaries.
        let rows = h.div_ceil(workers).div_ceil(b) * b;
        std::thread::scope(|scope| {
            for part in data.chunks_mut(rows * w * 4) {
                scope.spawn(move || pixelize_rows(part, w, part.len() / (4 * w), b, threshold));
            }
        });
    } else {
        pixelize_rows(data, w, h, b, threshold);
    }
}
fn pixelize_rows(data: &mut [u8], w: usize, h: usize, b: usize, threshold: Option<usize>) {
    for y in (0..h).step_by(b) {
        for x in (0..w).step_by(b) {
            let x1 = (x + b).min(w);
            let y1 = (y + b).min(h);
            let mut sum = [0u32; 3];
            let mut alpha = 0u32;
            for j in y..y1 {
                for p in data[(j * w + x) * 4..(j * w + x1) * 4].chunks_exact(4) {
                    let a = p[3] as u32;
                    alpha += a;
                    for c in 0..3 {
                        sum[c] += a * p[c] as u32;
                    }
                }
            }
            let n = ((x1 - x) * (y1 - y)) as u32;
            let mut out = [0u8; 4];
            if alpha != 0 {
                for c in 0..3 {
                    out[c] = ((sum[c] + alpha / 2) / alpha) as u8;
                }
                if let Some(percent) = threshold {
                    if alpha * 100 >= percent as u32 * 255 * n {
                        out[3] = 255;
                    } else {
                        out = [0; 4];
                    }
                } else {
                    out[3] = ((alpha + n / 2) / n) as u8;
                }
            }
            for j in y..y1 {
                for p in data[(j * w + x) * 4..(j * w + x1) * 4].chunks_exact_mut(4) {
                    p.copy_from_slice(&out);
                }
            }
        }
    }
}

impl PaintDocument {
    pub(crate) fn effect_margin(&self) -> i32 {
        let l = &self.state.layers[self.state.selected];
        (l.fx.reach()
            + self
                .ancestors(self.state.selected)
                .map(|i| self.state.layers[i].fx.reach())
                .sum::<usize>()) as i32
    }
    pub(crate) fn has_effects(&self) -> bool {
        self.state.layers.iter().any(|l| {
            !l.options.mask.is_empty()
                || l.options.track.rect.is_some()
                || l.fx.enabled()
                || l.filters.active()
                || l.folder
                || l.clipped
        })
    }
    pub(crate) fn effect_badge(&self, index: usize) -> &'static str {
        let l = &self.state.layers[index];
        if !l.options.mask.is_empty() || l.fx.enabled() || l.filters.active() {
            "ƒx · "
        } else {
            ""
        }
    }
    // A projected layer may extend beyond the document even when its
    // projection is visible. Keep its source and pivot independent of the crop.
    pub(super) fn project_art(&self, l: &Layer, area: Area) -> Option<Vec<u8>> {
        if l.options.source.is_empty()
            // Tile and custom shaders use full-canvas coordinates.
            || l.filters.passes.iter().any(|p|p.id>=24)
            || !l.filters.passes.iter().any(|p| p.id == 20)
            || !self.base().has_meta("art_surface")
        {
            return None;
        }
        let op = if l.options.track.rect.is_some() {
            l.options.track.affine(self.state.time.frame)?
        } else {
            Transform2D::IDENTITY
        };
        let renderer = self
            .base()
            .get_meta("art_surface")
            .try_to::<Callable>()
            .ok()?;
        let surface = renderer
            .call(&[
                GString::from(l.options.source.as_ref()).to_variant(),
                op.to_variant(),
            ])
            .try_to::<Array<Variant>>()
            .ok()?;
        if surface.len() != 3 {
            return None;
        }
        let origin = surface.at(0).try_to::<Vector2i>().ok()?;
        let dims = surface.at(1).try_to::<Vector2i>().ok()?;
        let raw = surface.at(2).try_to::<PackedByteArray>().ok()?;
        let (w, h) = (dims.x as usize, dims.y as usize);
        if w == 0 || h == 0 || w > 8192 || h > 8192 || raw.len() != 4 * w * h {
            return None;
        }
        let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
        for (y, row) in raw.as_slice().chunks_exact(4 * w).enumerate() {
            let mut alpha = row.chunks_exact(4).enumerate().filter(|(_, p)| p[3] != 0);
            if let Some((x, _)) = alpha.next() {
                x0 = x0.min(x);
                x1 = x1.max(alpha.next_back().map_or(x, |(j, _)| j) + 1);
                y0 = y0.min(y);
                y1 = y + 1;
            }
        }
        let (left, top, right, bottom) = area;
        let mut out = vec![0; (right - left) * (bottom - top) * 4];
        if x1 == 0 {
            return Some(out);
        }
        let mut margin = 4
            + l.fx.radius
            + l.fx.block
            + l.options
                .params
                .get(1)
                .copied()
                .unwrap_or(0.)
                .clamp(0., 64.) as usize;
        for p in &l.filters.passes {
            if matches!(p.id, 18 | 19) {
                margin +=
                    p.values[0].clamp(1., 128.) as usize * if p.values[2] == 1. { 2 } else { 1 };
            }
        }
        let (width, height) = (x1 - x0 + 2 * margin, y1 - y0 + 2 * margin);
        let ox = origin.x as i64 + x0 as i64 - margin as i64;
        let oy = origin.y as i64 + y0 as i64 - margin as i64;
        let lo = (ox.max(left as i64), oy.max(top as i64));
        let hi = (
            (ox + width as i64).min(right as i64),
            (oy + height as i64).min(bottom as i64),
        );
        if hi.0 <= lo.0 || hi.1 <= lo.1 {
            return Some(out);
        }
        let mut image = vec![0; 4 * width * height];
        for y in y0..y1 {
            let start = ((y - y0 + margin) * width + margin) * 4;
            let row = &mut image[start..start + (x1 - x0) * 4];
            row.copy_from_slice(&raw.as_slice()[(y * w + x0) * 4..(y * w + x1) * 4]);
            if !l.options.mask_disabled && !l.options.mask.is_empty() {
                for (j, p) in row.chunks_exact_mut(4).enumerate() {
                    let x = origin.x as i64 + (x0 + j) as i64;
                    let y = origin.y as i64 + y as i64;
                    let m = if (0..self.width as i64).contains(&x)
                        && (0..self.height as i64).contains(&y)
                    {
                        l.options.mask[y as usize * self.width + x as usize]
                    } else {
                        0
                    };
                    p[3] = ((p[3] as u16 * m as u16 + 127) / 255) as u8;
                }
            }
        }
        l.filters.render_local(
            &mut image,
            width,
            height,
            l.fx,
            &l.options.params,
            self.state.time.frame as f32 / self.state.time.fps as f32,
        );
        for y in lo.1..hi.1 {
            let dst = ((y as usize - top) * (right - left) + lo.0 as usize - left) * 4;
            let src = ((y - oy) as usize * width + (lo.0 - ox) as usize) * 4;
            let len = (hi.0 - lo.0) as usize * 4;
            out[dst..dst + len].copy_from_slice(&image[src..src + len]);
        }
        Some(out)
    }
    fn render_filters(&self, l: &Layer, area: Area, read: impl FnOnce(Area) -> Vec<u8>) -> Vec<u8> {
        let size = (self.width, self.height);
        let read = |a: Area| {
            let mut data = read(a);
            if !l.options.mask_disabled && l.options.mask.len() == self.width * self.height {
                for (i, p) in data.chunks_exact_mut(4).enumerate() {
                    let k = (a.1 + i / (a.2 - a.0)) * self.width + a.0 + i % (a.2 - a.0);
                    p[3] = ((p[3] as u16 * l.options.mask[k] as u16 + 127) / 255) as u8;
                }
            }
            data
        };
        if l.options.bypass {
            return read(area);
        }
        if let Some(data) = self.project_art(l, area) {
            return data;
        }
        let t = self.state.time.frame as f32 / self.state.time.fps as f32;
        if l.filters.passes.is_empty() && l.options.params.is_empty() && l.filters.basic == 0 {
            return l.fx.render(area, size, read);
        }
        let mut data = read((0, 0, self.width, self.height));
        l.filters.render(
            &mut data,
            self.width,
            self.height,
            t,
            l.fx,
            &l.options.params,
        );
        self.crop_track(data, area)
    }
    fn crop_track(&self, data: Vec<u8>, area: Area) -> Vec<u8> {
        if area == (0, 0, self.width, self.height) {
            return data;
        }
        let (x, y, x1, y1) = area;
        let mut crop = Vec::with_capacity((x1 - x) * (y1 - y) * 4);
        for j in y..y1 {
            crop.extend_from_slice(&data[4 * (j * self.width + x)..4 * (j * self.width + x1)]);
        }
        crop
    }
    pub(super) fn layer_render(&self, l: &Layer, area: Area) -> Vec<u8> {
        self.render_filters(l, area, |a| {
            self.geometry_pixels(l, a, self.state.time.frame)
        })
    }

    pub(super) fn geometry_pixels(&self, l: &Layer, (x, y, x1, y1): Area, frame: usize) -> Vec<u8> {
        if l.options.source.starts_with('S')
            && l.options.track.affine(frame).is_none()
            && let Some((rect, quad)) = l.options.track.corners(frame)
            && self.base().has_meta("shape_projection")
            && let Ok(project) = self
                .base()
                .get_meta("shape_projection")
                .try_to::<Callable>()
            && let Ok(bytes) = project
                .call(&[
                    GString::from(l.options.source.as_ref()).to_variant(),
                    Vector2i::new(self.width as i32, self.height as i32).to_variant(),
                    rect.to_variant(),
                    PackedVector2Array::from(quad.as_slice()).to_variant(),
                ])
                .try_to::<PackedByteArray>()
            && bytes.len() == self.width * self.height * 4
        {
            return self.crop_track(bytes.as_slice().to_vec(), (x, y, x1, y1));
        }
        // Render editable artwork at its destination resolution for affine motion.
        if (l.options.source.starts_with('T') || l.options.source.starts_with('S'))
            && let Some(op) = l.options.track.affine(frame)
            && op != Transform2D::IDENTITY
            && self.base().has_meta("art_renderer")
            && let Ok(renderer) = self.base().get_meta("art_renderer").try_to::<Callable>()
            && let Ok(bytes) = renderer
                .call(&[
                    GString::from(l.options.source.as_ref()).to_variant(),
                    op.to_variant(),
                    Vector2i::new(self.width as i32, self.height as i32).to_variant(),
                ])
                .try_to::<PackedByteArray>()
            && bytes.len() == self.width * self.height * 4
        {
            return self.crop_track(bytes.as_slice().to_vec(), (x, y, x1, y1));
        }
        if let Some(data) = l.options.track.render(&l.pixels, frame, (x, y, x1, y1)) {
            return data;
        }
        let mut data = Vec::with_capacity((x1 - x) * (y1 - y) * 4);
        for row in &l.pixels[y..y1] {
            data.extend_from_slice(&row[x * 4..x1 * 4]);
        }
        data
    }
    pub(super) fn group_render(&self, l: &Layer, layers: &[Layer], area: Area) -> Vec<u8> {
        self.render_filters(l, area, |a| {
            self.composite_layers(rect(a), layers).as_slice().to_vec()
        })
    }
}

#[godot_api(secondary)]
impl PaintDocument {
    #[func]
    fn shader_settings(&self, _group: bool) -> Array<Variant> {
        let l = &self.state.layers[self.state.selected];
        let fx = l.fx;
        let [r, g, b, a] = fx.rgba;
        varray![
            fx.block as i32,
            fx.radius as i32,
            fx.placement as i32,
            Color::from_rgba8(r, g, b, a),
            fx.sharp,
            fx.threshold as i32
        ]
    }
    #[func]
    fn preview_shaders(
        &mut self,
        group: bool,
        block: i32,
        radius: i32,
        placement: i32,
        color: Color,
        sharp: bool,
        threshold: i32,
    ) {
        let i = self.state.selected;
        if group != self.folder(i) {
            return;
        }
        let mut fx = Effects {
            block: block.clamp(0, 128) as usize,
            sharp: block > 0 && sharp,
            threshold: if block > 0 {
                threshold.clamp(1, 100) as usize
            } else {
                0
            },
            radius: radius.clamp(0, 64) as usize,
            placement: placement.clamp(0, 2) as usize,
            rgba: [color.r, color.g, color.b, color.a].map(|v| (v * 255.).round() as u8),
        };
        if !fx.enabled() {
            fx = Effects::default();
        }
        self.begin_action();
        self.state.layers[i].fx = fx;
    }
    #[func]
    fn apply_shader(&mut self, group: bool, bake_pixelize: bool) -> bool {
        self.bake(group, if bake_pixelize { -2 } else { -1 })
    }
    #[func]
    fn apply_filter(&mut self, group: bool, id: i32) -> bool {
        if id < 0 {
            return false;
        }
        self.bake(group, id)
    }
    #[func]
    fn apply_all_shaders(&mut self, group: bool) -> bool {
        self.bake(group, -3)
    }
    #[func]
    fn bake_particles(&mut self) -> bool {
        if !self.state.layers[self.state.selected]
            .options
            .source
            .starts_with('P')
        {
            return false;
        }
        self.bake(false, PARTICLE_SOURCE)
    }
    fn bake(&mut self, group: bool, id: i32) -> bool {
        let layers = &self.state.layers;
        let i = self.state.selected;
        if group != self.folder(i) || self.is_shape(i) {
            return false;
        }
        let first = self.first(i);
        if group && !(first..i).any(|j| !self.folder(j) && self.displayed(j)) {
            return false;
        }
        let applied = |key: usize| id == -3 || (id >= -2 && key / 8 == (id + 3) as usize);
        let track = &layers[i].options.track;
        // Procedural noise, glint and outline passes also use the render clock.
        let timed = |pass: &super::filters::Pass| {
            matches!(pass.id, 4..=7 | 16)
                || (pass.id == 25 && layers[i].filters.program.as_ref().is_some_and(|s| s.timed))
        };
        let animated = layers[i].options.source.starts_with('P')
            || layers[i]
                .filters
                .passes
                .iter()
                .any(|p| timed(p) && (id == -3 || p.id as i32 == id))
            || !track.cels.is_empty()
            || track.shaders.keys().any(|&k| applied(k))
            || layers[first..i]
                .iter()
                .any(|l| l.continuous_animation() || !l.options.track.cels.is_empty());
        let Some(mut result) = self.bake_frame(group, id, first, i) else {
            return false;
        };
        let t = &mut result.options.track;
        t.shaders.retain(|&k, _| !applied(k));
        t.curves.retain(|&(k, _), _| k < 8 || !applied(k));
        if animated {
            let original = self.state.clone();
            let current = original.time.frame;
            // Shortening playback can leave drawings and keys beyond the range.
            let end = original.layers[first..=i]
                .iter()
                .fold(original.time.count, |end, l| end.max(l.animation_end()));
            for f in 0..end {
                let mut rows = if f == current {
                    result.pixels.clone()
                } else {
                    self.state.seek(f);
                    let Some(frame) = self.bake_frame(group, id, first, i) else {
                        self.state = original;
                        return false;
                    };
                    frame.pixels
                };
                // Share unchanged scanlines, keeping each drawing independently editable.
                if let Some(prev) = f.checked_sub(1).and_then(|p| t.cels.get(&p)) {
                    for (row, old) in Arc::make_mut(&mut rows).iter_mut().zip(prev.iter()) {
                        if row == old {
                            *row = old.clone();
                        }
                    }
                }
                t.cels.insert(f, rows);
            }
            self.state = original;
            result.pixels = t.cels[&current].clone();
        } else {
            // A static result is one held drawing.
            t.cels.insert(0, result.pixels.clone());
        }
        let layers = &self.state.layers;
        result.folder = false;
        result.collapsed = false;
        let mut replacements = Vec::new();
        if group {
            for j in first..i {
                if !layers[j].visible && self.parent_index(j).is_some_and(|p| self.displayed(p)) {
                    for mut member in layers[self.first(j)..=j].iter().cloned() {
                        member.depth = member.depth - self.depth(j) + result.depth;
                        replacements.push(member);
                    }
                }
            }
        }
        replacements.push(result);
        let index = first + replacements.len() - 1;
        self.begin_action();
        self.state.layers.splice(first..=i, replacements);
        if group {
            self.select_layer(index as i32);
        }
        self.commit_action();
        true
    }
    fn bake_frame(&self, group: bool, id: i32, first: usize, i: usize) -> Option<Layer> {
        let bake_pixelize = id == -2;
        let layers = &self.state.layers;
        let mut source = layers[i].clone();
        let mut result = source.clone();
        source.options.bypass = false;
        source.options.track.rect = None;
        // A full stack includes the pre-effect mask. Preserve the exact composite
        // by consuming it once. A single pass leaves that mask editable.
        if id != -3 {
            source.options.mask = Arc::default();
        }
        result.options.source = Arc::default();
        result.options.unwarped.clear();
        if id == PARTICLE_SOURCE {
            // Keep the mask, shader stack and all property tracks editable.
            return Some(result);
        }
        if id == -3 {
            if !source.fx.enabled() && !source.filters.active() {
                return None;
            }
            result.fx = Effects::default();
            result.filters = Filters::default();
            result.options.mask = Arc::default();
            result.options.params.clear();
            result.options.bypass = false;
        } else if id >= 0 {
            let Some(k) = result
                .filters
                .passes
                .iter()
                .position(|p| p.id == id as usize)
            else {
                return None;
            };
            source.filters.passes = vec![result.filters.passes.remove(k)];
            if id == 25 {
                result.filters.program = None;
            }
            if id == 23 {
                result.filters.gradient = Arc::default();
            }
            source.filters.basic = 0;
            source.fx = Effects::default();
        } else {
            let fx = &mut source.fx;
            let pixelize = Effects {
                block: fx.block,
                sharp: fx.sharp,
                threshold: fx.threshold,
                ..Effects::default()
            };
            let outline = Effects {
                block: 0,
                sharp: false,
                threshold: 0,
                ..*fx
            };
            let (baked, remaining) = if bake_pixelize {
                (pixelize, outline)
            } else {
                (outline, pixelize)
            };
            if !baked.enabled() {
                return None;
            }
            *fx = baked;
            source.filters.passes.clear();
            let flag = if bake_pixelize { 5 } else { 10 };
            source.filters.basic &= flag;
            result.filters.basic &= !flag;
            result.fx = if remaining.enabled() {
                remaining
            } else {
                Effects::default()
            };
        }
        result.pixels = {
            let doc = &*self;
            let area = (0, 0, doc.width, doc.height);
            let data = if group {
                doc.group_render(&source, &doc.state.layers[first..i], area)
            } else {
                let mut l = source.clone();
                l.pixels = doc.state.layers[i].pixels.clone();
                doc.layer_render(&l, area)
            };
            Arc::new(
                data.chunks_exact(doc.width * 4)
                    .map(Arc::<[u8]>::from)
                    .collect(),
            )
        };
        Some(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cropped_render_matches_full_frame() {
        let size = (521, 307);
        let read = |(x, y, x1, y1): Area| {
            let mut bytes = Vec::new();
            for j in y..y1 {
                for i in x..x1 {
                    let alpha = if (i + 3 * j) % 97 < 23 { 180 } else { 0 };
                    bytes.extend_from_slice(&[i as u8, j as u8, 55, alpha]);
                }
            }
            bytes
        };
        for placement in 0..3 {
            let fx = Effects {
                block: 7,
                sharp: false,
                threshold: 50,
                radius: 5,
                placement,
                rgba: [12, 100, 80, 180],
            };
            let full = fx.render((0, 0, size.0, size.1), size, read);
            let part = fx.render((256, 256, 512, 307), size, read);
            for (row, bytes) in part.chunks_exact(256 * 4).enumerate() {
                let offset = ((row + 256) * size.0 + 256) * 4;
                assert_eq!(bytes, &full[offset..offset + bytes.len()]);
            }
        }
    }
    #[test]
    fn sharp_threshold_uses_average_alpha_before_rounding() {
        let mut pixels = [
            40, 80, 90, 12, 40, 80, 90, 12, 40, 80, 90, 242, 40, 80, 90, 242,
        ];
        pixelize(&mut pixels, 4, 1, 2, Some(50));
        assert_eq!(&pixels[..8], &[0; 8]);
        assert_eq!(&pixels[8..], &[40, 80, 90, 255, 40, 80, 90, 255]);
        let mixed = [255, 0, 0, 255, 0, 0, 0, 0];
        let mut pixels = mixed;
        pixelize(&mut pixels, 2, 1, 2, Some(50));
        assert_eq!(pixels, [255, 0, 0, 255, 255, 0, 0, 255]);
        pixels = mixed;
        pixelize(&mut pixels, 2, 1, 2, Some(51));
        assert_eq!(pixels, [0; 8]);
    }

    #[test]
    fn transparent_rgb_does_not_tint_pixel_blocks() {
        let mut pixels = [0, 0, 255, 0, 255, 0, 0, 255];
        pixelize(&mut pixels, 2, 1, 2, None);
        assert_eq!(pixels, [255, 0, 0, 128, 255, 0, 0, 128]);
    }
}
