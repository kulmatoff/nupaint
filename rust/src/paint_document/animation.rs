use super::*;
use std::collections::BTreeMap;

#[derive(Clone, PartialEq, Debug)]
pub(super) struct FrameGroup {
    pub name: String,
    pub start: usize,
    pub end: usize,
}
impl FrameGroup {
    pub fn valid(&self, count: usize) -> bool {
        !self.name.trim().is_empty()
            && self.name.len() <= 192
            && !self.name.chars().any(char::is_control)
            && self.start <= self.end
            && self.end < count
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Timing {
    pub frame: usize,
    pub count: usize,
    pub fps: usize,
}
impl Default for Timing {
    fn default() -> Self {
        Self {
            frame: 0,
            count: 48,
            fps: 12,
        }
    }
}

// Translation, scale, rotation in radians and four corner offsets in local pixels.
pub(crate) type PoseKey = [f32; 13];
pub(crate) const REST: PoseKey = [0., 0., 1., 1., 0., 0., 0., 0., 0., 0., 0., 0., 0.];
#[derive(Clone, PartialEq)]
pub(super) struct Track {
    pub rect: Option<Rect2>,
    pub base: PoseKey,
    pub poses: BTreeMap<usize, PoseKey>,
    pub alpha: BTreeMap<usize, [f32; 1]>,
    pub cels: BTreeMap<usize, Rows>,
    pub ease: usize,
    // Outgoing curves indexed by property and starting frame.
    pub curves: BTreeMap<(usize, usize), usize>,
    pub shaders: BTreeMap<usize, BTreeMap<usize, [f32; 1]>>,
    // Additive X/Y pixels, rotation degrees, period in frames and phase degrees.
    pub wave: [f32; 5],
}
impl Default for Track {
    fn default() -> Self {
        Self {
            rect: None,
            base: REST,
            poses: Default::default(),
            alpha: Default::default(),
            cels: Default::default(),
            ease: 0,
            curves: Default::default(),
            shaders: Default::default(),
            wave: [0., 0., 0., 24., 0.],
        }
    }
}
fn sample<const N: usize>(
    keys: &BTreeMap<usize, [f32; N]>,
    frame: usize,
    ease: usize,
    base: [f32; N],
) -> [f32; N] {
    let Some((&a, left)) = keys.range(..=frame).next_back() else {
        return keys.values().next().copied().unwrap_or(base);
    };
    if frame == a {
        return *left;
    }
    let Some((&b, right)) = keys.range(frame + 1..).next() else {
        return *left;
    };
    let t = (frame - a) as f32 / (b - a) as f32;
    let u = match ease {
        1 => t * t * (3. - 2. * t),
        2 => 0.,
        3..=46 => {
            use godot::classes::{
                Tween,
                tween::{EaseType, TransitionType},
            };
            use godot::obj::EngineEnum;
            let code = (ease - 3) as i32;
            Tween::interpolate_value(
                &0f64.to_variant(),
                &1f64.to_variant(),
                t as f64,
                1.,
                TransitionType::from_ord(1 + code / 4),
                EaseType::from_ord(code % 4),
            )
            .to::<f64>() as f32
        }
        _ => t,
    };
    std::array::from_fn(|i| left[i] + (right[i] - left[i]) * u)
}
pub(crate) fn corners(r: Rect2, k: PoseKey) -> [Vector2; 4] {
    let mid = r.center();
    let q = [Vector2::ZERO, Vector2::RIGHT, Vector2::ONE, Vector2::DOWN];
    std::array::from_fn(|i| {
        let local = (q[i] - Vector2::ONE * 0.5) * r.size + Vector2::new(k[5 + i * 2], k[6 + i * 2]);
        mid + Vector2::new(k[0], k[1]) + (local * Vector2::new(k[2], k[3])).rotated(k[4])
    })
}
pub(crate) fn project(r: Rect2, [a, b, c, d]: [Vector2; 4], p: Vector2) -> Vector2 {
    let (x, y, z) = (b - c, d - c, a - b + c - d);
    let g = z.cross(y) / x.cross(y);
    let h = x.cross(z) / x.cross(y);
    let uv = (p - r.position) / r.size;
    a + ((b - a) * ((1. + g) * uv.x) + (d - a) * ((1. + h) * uv.y)) / (1. + g * uv.x + h * uv.y)
}
impl Track {
    fn curve<const N: usize>(
        &self,
        id: usize,
        keys: &BTreeMap<usize, [f32; N]>,
        f: usize,
    ) -> usize {
        keys.range(..=f)
            .next_back()
            .and_then(|(&a, _)| self.curves.get(&(id, a)))
            .copied()
            .unwrap_or(self.ease)
    }
    fn shader_value(&self, id: usize, keys: &BTreeMap<usize, [f32; 1]>, f: usize) -> f32 {
        let ease = if crate::shaders::discrete(id) {
            2
        } else {
            self.curve(id, keys, f)
        };
        if id == 19 {
            let colors: BTreeMap<_, _> = keys
                .iter()
                .map(|(&frame, v)| {
                    let rgb = v[0] as u32;
                    (
                        frame,
                        [
                            (rgb >> 16) as f32,
                            ((rgb >> 8) & 255) as f32,
                            (rgb & 255) as f32,
                        ],
                    )
                })
                .collect();
            let [r, g, b] =
                sample(&colors, f, ease, [0.; 3]).map(|v| v.round().clamp(0., 255.) as u32);
            return ((r << 16) | (g << 8) | b) as f32;
        }
        sample(keys, f, ease, [0.])[0]
    }
    fn raw_pose(&self, f: usize) -> PoseKey {
        let mut k = sample(&self.poses, f, self.curve(1, &self.poses, f), self.base);
        for v in &mut k[2..4] {
            *v = v.abs().max(0.0001).copysign(*v);
        }
        k
    }
    fn remove_shader(&mut self, id: usize, f: usize) {
        self.curves.remove(&(id, f));
        if let Some(keys) = self.shaders.get_mut(&id) {
            keys.remove(&f);
            if keys.is_empty() {
                self.shaders.remove(&id);
            }
        }
    }
    pub(super) fn keyed(&self, id: usize, f: usize) -> bool {
        match id {
            1 => self.poses.contains_key(&f),
            2 => self.alpha.contains_key(&f),
            _ => self
                .shaders
                .get(&id)
                .is_some_and(|keys| keys.contains_key(&f)),
        }
    }
    pub fn hide_perspective(&mut self) {
        self.base[5..].fill(0.);
        for k in self.poses.values_mut() {
            k[5..].fill(0.)
        }
    }
    pub fn pose(&self, f: usize) -> PoseKey {
        let mut k = self.raw_pose(f);
        self.offset(f, &mut k, 1.);
        k
    }
    fn offset(&self, f: usize, k: &mut PoseKey, sign: f32) {
        let [x, y, angle, period, phase] = self.wave;
        let v = sign * (std::f32::consts::TAU * (f as f32 / period) + phase.to_radians()).sin();
        k[0] += x * v;
        k[1] += y * v;
        k[4] += angle.to_radians() * v;
    }
    pub fn corners(&self, f: usize) -> Option<(Rect2, [Vector2; 4])> {
        let r = self.rect?;
        let k = self.pose(f);
        if k == REST {
            return None;
        }
        Some((r, corners(r, k)))
    }
    fn set(&mut self, f: usize, k: PoseKey) {
        if self.poses.is_empty() {
            self.base = k
        } else {
            self.poses.insert(f, k);
        }
    }
    pub fn affine(&self, f: usize) -> Option<Transform2D> {
        let r = self.rect?;
        let k = self.pose(f);
        if k[5..].iter().any(|d| *d != 0.) {
            return None;
        }
        let mut op = Transform2D::from_cols(
            Vector2::RIGHT.rotated(k[4]) * k[2],
            Vector2::DOWN.rotated(k[4]) * k[3],
            Vector2::ZERO,
        );
        op.origin = r.center() + Vector2::new(k[0], k[1]) - op * r.center();
        Some(op)
    }
    pub fn inverse(&self, f: usize) -> Option<impl Fn(Vector2) -> Vector2 + use<>> {
        let (r, corners) = self.corners(f)?;
        let project = crate::paint_canvas::transform::inverse_quad(corners);
        Some(move |p| r.position + project(p) * r.size)
    }
    pub fn render(
        &self,
        rows: &Rows,
        f: usize,
        (x, y, x1, y1): (usize, usize, usize, usize),
    ) -> Option<Vec<u8>> {
        let k = self.pose(f);
        if self.rect.is_none() || k == REST {
            return None;
        }
        // Integer translations are common during playback and must preserve pixel art exactly.
        if k[2..] == REST[2..] && k[0].fract() == 0. && k[1].fract() == 0. {
            let mut data = vec![0; (x1 - x) * (y1 - y) * 4];
            let dx = k[0] as i64;
            let left = (x as i64 - dx).max(0);
            let right = (x1 as i64 - dx).min((rows[0].len() / 4) as i64);
            if right > left {
                let dst = 4 * (left + dx - x as i64) as usize;
                for (j, line) in data.chunks_exact_mut(4 * (x1 - x)).enumerate() {
                    if let Some(row) = rows.get(((y + j) as i64 - k[1] as i64) as usize) {
                        let src = &row[left as usize * 4..right as usize * 4];
                        line[dst..dst + src.len()].copy_from_slice(src);
                    }
                }
            }
            return Some(data);
        }
        let inv = self.inverse(f)?;
        let mut dst = vec![0; (x1 - x) * (y1 - y) * 4];
        let w = rows[0].len() / 4;
        for (j, line) in dst.chunks_exact_mut((x1 - x) * 4).enumerate() {
            for (i, p) in line.chunks_exact_mut(4).enumerate() {
                let v = inv(Vector2::new((i + x) as f32 + 0.5, (j + y) as f32 + 0.5))
                    - Vector2::ONE * 0.5;
                if !v.is_finite()
                    || v.x <= -1.
                    || v.y <= -1.
                    || v.x >= w as f32
                    || v.y >= rows.len() as f32
                {
                    continue;
                }
                let lo = v.floor();
                let d = v - lo;
                let mut rgb = [0.; 3];
                let mut alpha = 0.;
                for (dy, wy) in [(0, 1. - d.y), (1, d.y)] {
                    let Some(row) = rows.get((lo.y as i32 + dy) as usize) else {
                        continue;
                    };
                    for (dx, wx) in [(0, 1. - d.x), (1, d.x)] {
                        let ix = (lo.x as i32 + dx) as usize;
                        if ix >= w {
                            continue;
                        }
                        let src = &row[4 * ix..];
                        let a = wx * wy * src[3] as f32;
                        alpha += a;
                        for c in 0..3 {
                            rgb[c] += src[c] as f32 * a
                        }
                    }
                }
                if alpha >= 0.5 {
                    for c in 0..3 {
                        p[c] = (rgb[c] / alpha).round() as u8
                    }
                    p[3] = alpha.round() as u8;
                }
            }
        }
        Some(dst)
    }
}
impl Layer {
    pub(super) fn continuous_animation(&self) -> bool {
        let t = &self.options.track;
        self.options.source.starts_with('P')
            || self.filters.passes.iter().any(|p| {
                matches!(p.id, 4..=7 | 16)
                    || (p.id == 25 && self.filters.program.as_ref().is_some_and(|s| s.timed))
            })
            || !t.shaders.is_empty()
            || !t.alpha.is_empty()
            || !t.poses.is_empty()
            || t.wave[..3] != [0.; 3]
    }

    // A shorter playback range does not delete later keys.
    pub(super) fn animation_end(&self) -> usize {
        let t = &self.options.track;
        t.cels
            .keys()
            .chain(t.shaders.values().flat_map(|keys| keys.keys()))
            .chain(t.poses.keys())
            .chain(t.alpha.keys())
            .max()
            .map_or(0, |k| k + 1)
    }
}

impl State {
    pub(super) fn sync_cels(&mut self) {
        for l in &mut self.layers {
            if let Some((_, rows)) = l
                .options
                .track
                .cels
                .range_mut(..=self.time.frame)
                .next_back()
            {
                *rows = l.pixels.clone();
            }
        }
    }
    pub(super) fn seek(&mut self, f: usize) {
        self.time.frame = f;
        for l in &mut self.layers {
            generators::sample(l, f as f32 / self.time.fps as f32);
            let t = &l.options.track;
            if let Some((_, rows)) = t.cels.range(..=f).next_back() {
                l.pixels = rows.clone();
            }
            l.opacity = sample(&t.alpha, f, t.curve(2, &t.alpha, f), [l.opacity])[0].clamp(0., 1.);
            for (&id, keys) in &t.shaders {
                let v = t.shader_value(id, keys, f);
                let Some((_, lo, hi)) = crate::shaders::property_spec(id) else {
                    continue;
                };
                let v = v.clamp(lo, hi);
                let section = id / 8 - 1;
                let j = id % 8;
                match (section, j) {
                    (0, 0) if l.fx.block > 0 => l.fx.block = v.round() as usize,
                    (0, 1) => l.fx.threshold = v.round() as usize,
                    (1, 0) if l.fx.radius > 0 => l.fx.radius = v.round() as usize,
                    (1, 1) => l.fx.rgba[3] = (v * 2.55).round() as u8,
                    (0, 2) => l.fx.sharp = v > 0.5,
                    (1, 2) => l.fx.placement = v as usize,
                    (1, 3) => l.fx.rgba[..3].copy_from_slice(&(v as u32).to_be_bytes()[1..]),
                    (1, 5) => {
                        if let Some(bits) = l.options.params.first_mut() {
                            *bits = v;
                        }
                    }
                    (1, 4) | (22, 4) => {
                        let slot = if section == 1 { 1 } else { 4 };
                        if let Some(p) = l.options.params.get_mut(slot) {
                            *p = v;
                        }
                    }
                    (25 | 26 | 28, 4..=7) => {
                        let base = match section {
                            26 => 40,
                            28 => 46,
                            _ => 32,
                        };
                        if let Some(p) = l.options.params.get_mut(base + j - 4) {
                            *p = v;
                        }
                    }
                    (s, field) if s >= 2 && field < 4 => {
                        if let Some(pass) = l.filters.passes.iter_mut().find(|p| p.id == s - 2) {
                            if field == 3 && matches!(s, 4 | 22) {
                                let angle = (2. * (18. / v).atan().to_degrees()).clamp(15., 130.);
                                pass.values[3] = angle;
                                if let Some(zoom) =
                                    l.options.params.get_mut(2 + usize::from(s == 22))
                                {
                                    *zoom = 100. * v / 18. * (angle.to_radians() * 0.5).tan();
                                }
                            } else {
                                pass.values[field] = v;
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}
impl PaintDocument {
    pub(crate) fn has_perspective(&self) -> bool {
        self.motion(self.state.selected).1[5..]
            .iter()
            .any(|v| *v != 0.)
    }

    pub(crate) fn affine_point(&self, p: Vector2) -> Vector2 {
        let mut track = self.state.layers[self.state.selected].options.track.clone();
        track.hide_perspective();
        track
            .affine(self.state.time.frame)
            .map_or(p, |op| op.affine_inverse() * p)
    }
    pub(crate) fn shader_sample(&self, id: usize) -> Option<f32> {
        let t = &self.state.layers[self.state.selected].options.track;
        let f = self.state.time.frame;
        let keys = t.shaders.get(&id)?;
        let (_, lo, hi) = crate::shaders::property_spec(id)?;
        Some(t.shader_value(id, keys, f).clamp(lo, hi))
    }
    pub(crate) fn shader_key_state(&self, id: usize) -> i32 {
        let t = &self.state.layers[self.state.selected].options.track;
        if t.keyed(id, self.state.time.frame) {
            2
        } else if t.shaders.contains_key(&id) {
            1
        } else {
            0
        }
    }
    pub(crate) fn shader_key(&mut self, id: usize, v: f32, toggle: bool) {
        let Some((_, lo, hi)) = crate::shaders::property_spec(id) else {
            return;
        };
        if !toggle && self.shader_key_state(id) == 0 {
            return;
        }
        self.begin_action();
        let f = self.state.time.frame;
        let t = &mut self.state.layers[self.state.selected].options.track;
        if toggle && t.keyed(id, f) {
            t.remove_shader(id, f);
            self.state.seek(f);
        } else {
            t.shaders
                .entry(id)
                .or_default()
                .insert(f, [v.clamp(lo, hi)]);
        }
    }
    pub(crate) fn motion(&self, i: usize) -> (Option<Rect2>, PoseKey) {
        let t = &self.state.layers[i].options.track;
        (t.rect, t.pose(self.state.time.frame))
    }
    pub(crate) fn motion_bounds(&self, i: usize) -> Rect2 {
        let (rect, key) = self.motion(i);
        let rect = rect.unwrap_or_else(|| content_bounds(&self.state.layers[i].pixels));
        let q = corners(rect, key);
        q.iter()
            .fold(Rect2::new(q[0], Vector2::ZERO), |r, p| r.expand(*p))
    }
    // Apply a group edit to the evaluated corners, keeping each layer's own pivot and keys.
    pub(crate) fn group_motion(&self, i: usize, group: Rect2, delta: PoseKey) -> (Rect2, PoseKey) {
        let (rect, old) = self.motion(i);
        let Some(rect) = rect else {
            return (group, delta);
        };
        if delta == REST {
            return (rect, old);
        }
        let dest = corners(group, delta);
        let mapped = corners(rect, old).map(|p| project(group, dest, p));
        let center = project(group, dest, rect.center() + Vector2::new(old[0], old[1]));
        let scale = Vector2::new(old[2] * delta[2], old[3] * delta[3]);
        let angle = old[4] + delta[4];
        let mut k = REST;
        k[..5].copy_from_slice(&[
            center.x - rect.center().x,
            center.y - rect.center().y,
            scale.x,
            scale.y,
            angle,
        ]);
        for (j, p) in corners(rect, k).iter().enumerate() {
            let off = (mapped[j] - *p).rotated(-angle) / scale;
            if off.length() > 0.0005 {
                k[5 + 2 * j] = off.x;
                k[6 + 2 * j] = off.y;
            }
        }
        (rect, k)
    }
    pub(crate) fn set_motion(&mut self, i: usize, r: Rect2, k: PoseKey) {
        let t = &mut self.state.layers[i].options.track;
        t.rect = Some(r);
        let mut key = k;
        t.offset(self.state.time.frame, &mut key, -1.);
        t.set(self.state.time.frame, key);
    }
    pub(crate) fn local_point(&self, p: Vector2) -> Vector2 {
        self.state.layers[self.state.selected]
            .options
            .track
            .inverse(self.state.time.frame)
            .map_or(p, |inv| inv(p))
    }
}
#[godot_api(secondary)]
impl PaintDocument {
    #[func]
    fn source_point(&self, p: Vector2) -> Vector2 {
        self.local_point(p)
    }
    #[func]
    fn projected_point(&self, p: Vector2) -> Vector2 {
        let t = &self.state.layers[self.state.selected].options.track;
        let Some((r, [a, b, c, d])) = t.corners(self.state.time.frame) else {
            return p;
        };
        project(r, [a, b, c, d], p)
    }
    #[func]
    fn frame_groups(&self) -> Array<Variant> {
        self.state
            .groups
            .iter()
            .map(|g| {
                varray![&GString::from(g.name.as_str()), g.start as i32, g.end as i32].to_variant()
            })
            .collect()
    }
    #[func]
    fn set_frame_group(&mut self, index: i32, name: GString, start: i32, end: i32) -> bool {
        let group = FrameGroup {
            name: name.to_string().trim().to_owned(),
            start: start as usize,
            end: end as usize,
        };
        if self.pending.is_some()
            || index < -1
            || index >= self.state.groups.len() as i32
            || !group.valid(self.state.time.count)
            || self
                .state
                .groups
                .iter()
                .enumerate()
                .any(|(i, g)| i != index as usize && g.start <= group.end && group.start <= g.end)
        {
            return false;
        }
        self.begin_action();
        if index >= 0 {
            self.state.groups.remove(index as usize);
        }
        self.state.groups.push(group);
        self.state.groups.sort_by_key(|g| g.start);
        self.commit_action();
        true
    }
    #[func]
    fn remove_frame_group(&mut self, index: i32) {
        if self.pending.is_none() && (index as usize) < self.state.groups.len() {
            self.begin_action();
            self.state.groups.remove(index as usize);
            self.commit_action();
        }
    }
    #[func]
    fn timeline_time(&self) -> Vector3i {
        let t = self.state.time;
        Vector3i::new(t.frame as i32, t.count as i32, t.fps as i32)
    }
    #[func]
    fn timeline_seek(&mut self, frame: i32) {
        if self.pending.is_none() && (frame as usize) < self.state.time.count {
            self.state.seek(frame as usize)
        }
    }
    #[func]
    fn timeline_channels(&self) -> Array<Variant> {
        let t = &self.state.layers[self.state.selected].options.track;
        let mut result = Array::new();
        for (&id, keys) in &t.shaders {
            if let Some((name, _, _)) = crate::shaders::property_spec(id) {
                let frames: Vec<i32> = keys.keys().map(|f| *f as i32).collect();
                let row = varray![
                    id as i32,
                    &GString::from(&name),
                    &PackedInt32Array::from(frames.as_slice()),
                    crate::shaders::discrete(id)
                ];
                result.push(&row.to_variant());
            }
        }
        result
    }
    #[func]
    fn timeline_properties(&self) -> Array<Variant> {
        let l = &self.state.layers[self.state.selected];
        let fx = &l.fx;
        let param = |i: usize, default: f32| l.options.params.get(i).copied().unwrap_or(default);
        let mut values = BTreeMap::new();
        if fx.block > 0 {
            values.extend([
                (8, fx.block as f32),
                (9, fx.threshold as f32),
                (10, u8::from(fx.sharp) as f32),
            ]);
        }
        if fx.radius > 0 {
            values.extend([
                (16, fx.radius as f32),
                (17, fx.rgba[3] as f32 / 2.55),
                (18, fx.placement as f32),
                (
                    19,
                    u32::from_be_bytes([0, fx.rgba[0], fx.rgba[1], fx.rgba[2]]) as f32,
                ),
                (20, param(1, 0.)),
                (21, param(0, 511.)),
            ]);
        }
        for pass in &l.filters.passes {
            let s = pass.id + 2;
            for (j, &v) in pass.values.iter().enumerate() {
                let value = if j == 3 && matches!(s, 4 | 22) {
                    let zoom = if s == 4 {
                        param(2, 100.)
                    } else {
                        param(3, 150.)
                    };
                    18. * (zoom / 100.).clamp(0.01, 10.)
                        / (v.clamp(15., 130.).to_radians() * 0.5).tan()
                } else {
                    v
                };
                values.insert((s + 1) * 8 + j, value);
            }
            if s == 28 {
                for (j, default) in [18., -45., 60., 20.].into_iter().enumerate() {
                    values.insert(236 + j, param(46 + j, default));
                }
            }
            if s == 26 {
                for j in 0..4 {
                    values.insert(220 + j, param(40 + j, if j == 3 { 50. } else { 0. }));
                }
            }
            if s == 25 {
                for j in 0..4 {
                    values.insert(212 + j, param(32 + j, if j == 3 { 100. } else { 0. }));
                }
            }
            if s == 22 {
                values.insert(188, param(4, 15.));
            }
        }
        let mut result = Array::new();
        let tracks = &l.options.track.shaders;
        for (&id, &v) in &values {
            let Some((name, lo, hi)) = crate::shaders::property_spec(id) else {
                continue;
            };
            let name = if (224..228).contains(&id)
                && let Some(program) = &l.filters.program
            {
                let label = if id == 224 {
                    "Mix"
                } else if let Some(label) = &program.labels[id - 225] {
                    label.as_str()
                } else {
                    continue;
                };
                format!("{} · {label}", program.name)
            } else {
                name
            };
            let frames: Vec<i32> = tracks
                .get(&id)
                .into_iter()
                .flat_map(|keys| keys.keys().map(|&k| k as i32))
                .collect();
            let mut choices = PackedStringArray::new();
            for &choice in crate::shaders::choices(id) {
                choices.push(&GString::from(choice));
            }
            let row = varray![
                id as i32,
                &GString::from(&name),
                &PackedInt32Array::from(frames.as_slice()),
                crate::shaders::discrete(id),
                lo,
                hi,
                self.shader_sample(id).unwrap_or(v),
                &choices
            ];
            result.push(&row.to_variant());
        }
        result
    }
    #[func]
    fn key_curve(&self, id: i32) -> i32 {
        let t = &self.state.layers[self.state.selected].options.track;
        let f = self.state.time.frame;
        if id == 0 {
            return t.ease as i32;
        }
        if !t.keyed(id as usize, f) {
            return -1;
        }
        *t.curves.get(&(id as usize, f)).unwrap_or(&t.ease) as i32
    }
    #[func]
    fn timeline_info(&self) -> Array<Variant> {
        let l = &self.state.layers[self.state.selected];
        let t = &l.options.track;
        let keys = |v: Vec<usize>| {
            PackedInt32Array::from(
                v.into_iter()
                    .map(|n| n as i32)
                    .collect::<Vec<_>>()
                    .as_slice(),
            )
        };
        let pose = t.raw_pose(self.state.time.frame);
        varray![
            &keys(t.cels.keys().copied().collect()),
            &keys(t.poses.keys().copied().collect()),
            &keys(t.alpha.keys().copied().collect()),
            &PackedFloat32Array::from(&pose[..]),
            l.opacity,
            t.ease as i32,
            l.folder,
            l.options.source.is_empty(),
            &PackedFloat32Array::from(&t.wave[..])
        ]
    }
    #[func]
    fn timeline_edit(&mut self, action: GString, value: i32, values: PackedFloat32Array) {
        if self.pending.is_some() {
            return;
        }
        let f = self.state.time.frame;
        self.begin_action();
        let l = &mut self.state.layers[self.state.selected];
        let t = &mut l.options.track;
        let action = action.to_string();
        match action.as_str() {
            "fps" => {
                self.state.time.fps = value.clamp(1, 60) as usize;
                self.state.seek(f);
            }
            "length" => {
                self.state.time.count = value.clamp(1, 600) as usize;
                let count = self.state.time.count;
                self.state.groups.retain_mut(|g| {
                    g.end = g.end.min(count - 1);
                    g.start < count
                });
                self.state.seek(f.min(count - 1));
            }
            "ease" => {
                let id = values.as_slice().first().copied().unwrap_or(0.) as usize;
                let curve = value.clamp(0, 46) as usize;
                if id == 0 {
                    t.ease = curve;
                } else if t.keyed(id, f) {
                    t.curves.insert((id, f), curve);
                }
                self.state.seek(f);
            }
            "blank" | "duplicate" if !l.folder && l.options.source.is_empty() => {
                if !t.cels.contains_key(&f) {
                    t.cels.entry(0).or_insert_with(|| l.pixels.clone());
                    if action == "blank" && f > 0 {
                        l.pixels = layer(String::new(), false, self.width, self.height).pixels;
                    }
                    t.cels.insert(f, l.pixels.clone());
                }
            }
            "delete_cel" => {
                if f != 0 {
                    t.cels.remove(&f);
                    l.options.unwarped.remove(&f);
                    self.state.seek(f)
                }
            }
            "opacity" => {
                t.alpha.insert(f, [l.opacity]);
            }
            "delete_opacity" => {
                t.alpha.remove(&f);
                t.curves.remove(&(2, f));
                self.state.seek(f);
            }
            "delete_pose" => {
                t.poses.remove(&f);
                t.curves.remove(&(1, f));
            }
            "reset" if !l.folder => {
                t.set(f, REST);
                if t.poses.is_empty() && t.wave[..3] == [0.; 3] {
                    t.rect = None;
                }
            }
            "wave" if !l.folder => {
                let a = values.as_slice();
                if a.len() == 5 && a.iter().all(|v| v.is_finite() && v.abs() <= 1e6) && a[3] >= 1. {
                    if t.rect.is_none() {
                        t.rect = Some(content_bounds(&l.pixels));
                    }
                    t.wave.copy_from_slice(a);
                }
            }
            "key" | "pose" if !l.folder => {
                let mut k = t.raw_pose(f);
                if action == "pose" {
                    let a = values.as_slice();
                    if a.len() != 5
                        || !a.iter().all(|x| x.is_finite() && x.abs() <= 1e6)
                        || a[2] == 0.
                        || a[3] == 0.
                    {
                        self.cancel_action();
                        return;
                    }
                    k[..5].copy_from_slice(a);
                }
                if t.rect.is_none() {
                    t.rect = Some(content_bounds(&l.pixels));
                }
                if action == "key" {
                    t.poses.insert(f, k);
                } else {
                    t.set(f, k);
                }
            }
            "shader" => {
                let id = value as usize;
                if let (Some((_, lo, hi)), Some(&v)) =
                    (crate::shaders::property_spec(id), values.as_slice().first())
                    && v.is_finite()
                {
                    t.shaders
                        .entry(id)
                        .or_default()
                        .insert(f, [v.clamp(lo, hi)]);
                    self.state.seek(f);
                }
            }
            "delete_shader" => {
                t.remove_shader(value as usize, f);
                self.state.seek(f);
            }
            "move_cel" | "move_pose" | "move_opacity" | "move_shader"
                if (value as usize) < self.state.time.count =>
            {
                let d = value as usize;
                let copy = values.as_slice().get(1) == Some(&1.);
                fn shift<T: Clone>(
                    m: &mut BTreeMap<usize, T>,
                    f: usize,
                    d: usize,
                    copy: bool,
                ) -> bool {
                    if !m.contains_key(&d)
                        && let Some(v) = if copy {
                            m.get(&f).cloned()
                        } else {
                            m.remove(&f)
                        }
                    {
                        m.insert(d, v);
                        true
                    } else {
                        false
                    }
                }
                let id = match action.as_str() {
                    "move_pose" => 1,
                    "move_opacity" => 2,
                    "move_shader" => values.as_slice().first().copied().unwrap_or(0.) as usize,
                    _ => 0,
                };
                // A held drawing can be copied from any point in its exposure.
                let source_frame = if copy && id == 0 {
                    t.cels.range(..=f).next_back().map_or(f, |(&key, _)| key)
                } else {
                    f
                };
                let moved = match action.as_str() {
                    "move_shader" => t
                        .shaders
                        .get_mut(&id)
                        .is_some_and(|keys| shift(keys, f, d, copy)),
                    "move_cel" => (copy || f != 0) && shift(&mut t.cels, source_frame, d, copy),
                    "move_pose" => shift(&mut t.poses, f, d, copy),
                    _ => shift(&mut t.alpha, f, d, copy),
                };
                if moved {
                    if id == 0 {
                        shift(&mut l.options.unwarped, source_frame, d, copy);
                    }
                    if let Some(curve) = if copy {
                        t.curves.get(&(id, f)).copied()
                    } else {
                        t.curves.remove(&(id, f))
                    } {
                        t.curves.insert((id, d), curve);
                    }
                    self.state.seek(d)
                }
            }
            _ => {}
        }
        self.commit_action();
    }
}
fn content_bounds(rows: &Rows) -> Rect2 {
    let (w, h) = (rows[0].len() / 4, rows.len());
    let (mut x, mut y, mut r, mut b) = (w, h, 0, 0);
    for (j, row) in rows.iter().enumerate() {
        for (i, p) in row.chunks_exact(4).enumerate() {
            if p[3] != 0 {
                x = x.min(i);
                r = r.max(i + 1);
                y = y.min(j);
                b = j + 1;
            }
        }
    }
    if r == 0 {
        return Rect2::from_components(0., 0., w as f32, h as f32);
    }
    Rect2::from_components(x as f32, y as f32, (r - x) as f32, (b - y) as f32)
}

#[godot_api(secondary)]
impl PaintDocument {
    #[func]
    fn onion_pixels(&self, direction: i32) -> PackedByteArray {
        let l = &self.state.layers[self.state.selected];
        let cels = &l.options.track.cels;
        let f = self.state.time.frame;
        let Some((&current, _)) = cels.range(..=f).next_back() else {
            return PackedByteArray::new();
        };
        let adjacent = if direction < 0 {
            cels.range(..current).next_back()
        } else {
            cels.range(f + 1..).next()
        };
        let Some((&frame, rows)) = adjacent else {
            return PackedByteArray::new();
        };
        let mut data = l
            .options
            .track
            .render(rows, frame, (0, 0, self.width, self.height))
            .unwrap_or_else(|| rows.iter().flat_map(|r| r.iter().copied()).collect());
        for p in data.chunks_exact_mut(4) {
            p[..3].copy_from_slice(if direction < 0 {
                &[255, 96, 93]
            } else {
                &[68, 197, 255]
            });
        }
        PackedByteArray::from(data.as_slice())
    }
}

// Keep exporting independent of the live playhead and any subsequent edits.
// Rows remain shared until the user changes the drawing.
#[godot_api(secondary)]
impl PaintDocument {
    #[func]
    pub(super) fn timeline_snapshot(&self) -> Gd<PaintDocument> {
        let mut copy = PaintDocument::new_gd();
        {
            let mut d = copy.bind_mut();
            d.state = self.state.clone();
            d.width = self.width;
            d.height = self.height;
        }
        for name in ["art_renderer", "art_surface", "shape_projection"] {
            if self.base().has_meta(name) {
                copy.set_meta(name, &self.base().get_meta(name));
            }
        }
        copy
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn interpolation_clamps_and_holds() {
        let keys = BTreeMap::from([(2, [0.]), (6, [16.])]);
        assert_eq!(sample(&keys, 0, 0, [5.]), [0.]);
        assert_eq!(sample(&keys, 3, 0, [5.]), [4.]);
        assert_eq!(sample(&keys, 3, 1, [5.]), [2.5]);
        assert_eq!(sample(&keys, 5, 2, [5.]), [0.]);
        assert_eq!(sample(&keys, 6, 2, [5.]), [16.]);
        assert_eq!(sample(&keys, 8, 0, [5.]), [16.]);
    }
    #[test]
    fn motion_is_additive_and_integer_moves_are_lossless() {
        let mut t = Track {
            rect: Some(Rect2::from_components(0., 0., 2., 1.)),
            wave: [1., 0., 0., 4., 0.],
            ..Default::default()
        };
        let rows: Rows = Arc::new(vec![Arc::from([1, 2, 3, 97, 4, 5, 6, 255])]);
        assert_eq!(
            t.render(&rows, 1, (0, 0, 2, 1)).unwrap(),
            [0, 0, 0, 0, 1, 2, 3, 97]
        );
        t.base[0] = -1.;
        assert!(t.render(&rows, 1, (0, 0, 2, 1)).is_none());
        assert_eq!(
            t.render(&rows, 0, (0, 0, 2, 1)).unwrap(),
            [4, 5, 6, 255, 0, 0, 0, 0]
        );
    }
    #[test]
    fn editing_duplicate_does_not_touch_original() {
        let mut l = layer("Draw".into(), false, 1, 1);
        l.options.track.cels = BTreeMap::from([(0, l.pixels.clone()), (4, l.pixels.clone())]);
        let mut state = State {
            layers: vec![l],
            ..Default::default()
        };
        state.seek(6);
        state.layers[0].pixels = layer("New".into(), true, 1, 1).pixels;
        state.sync_cels();
        state.seek(3);
        assert_eq!(state.layers[0].pixels[0][3], 0);
        state.seek(4);
        assert_eq!(state.layers[0].pixels[0][3], 255);
    }
}

impl PaintDocument {
    pub(crate) fn import_gif(&mut self, w: usize, h: usize, delays: &[usize], data: &[u8]) -> bool {
        if w > self.width || h > self.height || self.pending.is_some() {
            return false;
        }
        let time = self.state.time;
        let fresh = time == Timing::default()
            && self.state.groups.is_empty()
            && self.state.layers.iter().all(|l| {
                let t = &l.options.track;
                !l.options.source.starts_with('P')
                    && t.cels.is_empty()
                    && t.shaders.is_empty()
                    && t.poses.is_empty()
                    && t.alpha.is_empty()
                    && t.wave[..3].iter().all(|&v| v == 0.)
            });
        let mut fps = time.fps;
        if fresh {
            fps = (1..=60)
                .find(|&rate| delays.iter().all(|d| d * rate % 100 == 0))
                .unwrap_or(60);
            fps *= 12usize.div_ceil(fps);
        }
        let schedule = |rate: usize| {
            let (mut elapsed, mut end) = (0, time.frame);
            let mut keys = Vec::new();
            for &delay in delays {
                keys.push(end);
                elapsed += delay;
                end = (end + 1).max(time.frame + (elapsed * rate + 50) / 100);
            }
            (keys, end)
        };
        if fresh {
            while fps > 1 && schedule(fps).1 > 600 {
                fps -= 1;
            }
        }
        let (keys, end) = schedule(fps);
        if end > 600 {
            return false;
        }
        self.begin_action();
        self.insert_empty(self.unique("Cat GIF".into(), None));
        let l = &mut self.state.layers[self.state.selected];
        let blank = l.pixels.clone();
        let cels = &mut l.options.track.cels;
        if time.frame > 0 {
            cels.insert(0, blank.clone());
        }
        let x = (self.width - w) / 2 * 4;
        for (key, pixels) in keys.into_iter().zip(data.chunks_exact(w * h * 4)) {
            let mut rows = (*blank).clone();
            for (dst, src) in rows
                .iter_mut()
                .skip((self.height - h) / 2)
                .zip(pixels.chunks_exact(w * 4))
            {
                let mut row = vec![0; self.width * 4];
                row[x..x + src.len()].copy_from_slice(src);
                *dst = Arc::from(row);
            }
            cels.insert(key, Arc::new(rows));
        }
        self.state.time.fps = fps;
        self.state.time.count = if fresh { end } else { time.count.max(end) };
        self.state.seek(time.frame);
        self.commit_action();
        true
    }
}
