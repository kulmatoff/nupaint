use super::colors::{self, Rgb};
use super::*;

pub(super) const COUNT: usize = 27;
#[derive(Default, Clone, PartialEq)]
pub(super) struct Filters {
    pub basic: u8,
    pub passes: Vec<Pass>,
    pub palette: Vec<Rgb>,
    pub program: Option<Arc<crate::formula::Shader>>,
    pub gradient: Arc<[u8]>,
}
#[derive(Clone, PartialEq)]
pub(super) struct Pass {
    pub id: usize,
    pub animate: u8,
    pub values: [f32; 4],
}

fn wave(value: f32, time: f32) -> f32 {
    value + (time * std::f32::consts::PI).sin() * (value.abs() * 0.25).max(1.)
}
fn noise(x: i32, y: i32, seed: i32) -> f32 {
    let mut n = (x as u32).wrapping_mul(374761393)
        ^ (y as u32).wrapping_mul(668265263)
        ^ (seed as u32).wrapping_mul(2246822519);
    n = (n ^ (n >> 13)).wrapping_mul(1274126177);
    (n ^ (n >> 16)) as f32 / u32::MAX as f32
}
fn field(x: f32, y: f32, seed: i32) -> f32 {
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * (t * t * (3. - 2. * t));
    let line = |j| mix(noise(i, j, seed), noise(i + 1, j, seed), x - i as f32);
    mix(line(j), line(j + 1), y - j as f32)
}
fn byte(x: f32) -> u8 {
    x.round().clamp(0., 255.) as u8
}
fn pixel(src: &[u8], w: usize, h: usize, x: i32, y: i32) -> [u8; 4] {
    if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
        return [0; 4];
    }
    let i = (y as usize * w + x as usize) * 4;
    src[i..i + 4].try_into().unwrap()
}
impl Filters {
    pub fn active(&self) -> bool {
        !self.passes.is_empty() || self.basic != 0
    }
    pub fn render(&self, data: &mut [u8], w: usize, h: usize, t: f32, fx: Effects, params: &[f32]) {
        self.render_stack(data, w, h, t, fx, params, false)
    }
    pub(super) fn render_local(
        &self,
        data: &mut [u8],
        w: usize,
        h: usize,
        fx: Effects,
        params: &[f32],
        time: f32,
    ) {
        self.render_stack(data, w, h, time, fx, params, true)
    }
    fn render_stack(
        &self,
        data: &mut [u8],
        w: usize,
        h: usize,
        t: f32,
        fx: Effects,
        params: &[f32],
        local: bool,
    ) {
        let get = |i: usize, d: f32| params.get(i).copied().unwrap_or(d);
        let mut order = vec![0, 1];
        order.extend(self.passes.iter().map(|p| p.id + 2));
        order.sort_by_key(|&id| {
            let v = get(if id >= 27 { 44 + id - 27 } else { 5 + id }, -1.) as i32;
            if v < 0 { i32::MAX } else { v }
        });
        for id in order {
            if id == 0 {
                if fx.block > 0 {
                    effects::pixelize(
                        data,
                        w,
                        h,
                        fx.block.clamp(1, 128),
                        fx.sharp.then_some(fx.threshold.clamp(1, 100)),
                    )
                }
                continue;
            }
            if id == 1 {
                if fx.radius > 0 {
                    let mut outline = fx;
                    outline.radius = fx.radius.clamp(1, 64);
                    outline.directional(
                        data,
                        w,
                        h,
                        get(0, 511.) as usize,
                        (get(1, 0.) as usize).min(64),
                    );
                }
                continue;
            }
            let pass = self.passes.iter().find(|p| p.id + 2 == id).unwrap();
            let v = pass.values;
            let [a, b, c, d] = v;
            match pass.id {
                0 => colors::map(data, w, &self.palette, a as i32),
                1 => {
                    let palette = colors::palette(data, (a as usize).clamp(2, 256), b as i32);
                    colors::map(data, w, &palette, c as i32);
                }
                2 => cube(data, w, h, v, get(2, 100.) / 100., 0.),
                18 | 19 => soften(
                    data,
                    w,
                    h,
                    (a as usize).clamp(1, 128),
                    b,
                    pass.id == 19,
                    c as usize,
                ),
                20 => project(
                    data,
                    w,
                    h,
                    v,
                    get(3, 150.) / 100.,
                    (get(4, 15.) / 100.).clamp(0.01, 1.),
                    local,
                ),
                21 => toon(data, w, h, a, b, c, d),
                26 => super::revolve::render(data, w, h, v, params),
                25 => {
                    if let Some(program) = &self.program {
                        program.render(data, w, h, t, v);
                    }
                }
                24 => super::tile::render(data, w, h, v, params),
                23 => {
                    if !self.gradient.is_empty() {
                        super::gradient::render(
                            data,
                            w,
                            &self.gradient,
                            None,
                            &[],
                            Some((v, params)),
                        );
                    }
                }
                22 => transform_image(data, w, h, a, b, c, d),
                3..=7 => spatial(data, w, h, t, pass.id, [a, b, c, d]),
                _ => adjust(data, w, h, t, pass.id, a),
            }
        }
    }
}

// Chebyshev distance in 8x8 blocks to the nearest nontransparent texel.
// A ray can cross distance-1 entire blocks before it needs another alpha test.
fn extrusion_distances(src: &[u8], w: usize, h: usize) -> (Vec<u16>, [usize; 4]) {
    let (cols, rows) = (w.div_ceil(8), h.div_ceil(8));
    let mut dist = vec![u16::MAX; cols * rows];
    let mut bounds = [w, h, 0, 0];
    for (y, row) in src.chunks_exact(4 * w).enumerate() {
        for (x, block) in row.chunks(32).enumerate() {
            let k = y / 8 * cols + x;
            if dist[k] != 0 && block.iter().skip(3).step_by(4).any(|a| *a != 0) {
                dist[k] = 0;
                bounds[0] = bounds[0].min(x * 8);
                bounds[1] = bounds[1].min(y / 8 * 8);
                bounds[2] = bounds[2].max(x * 8 + 8);
                bounds[3] = bounds[3].max(y / 8 * 8 + 8);
            }
        }
    }
    for reverse in [false, true] {
        for i in 0..dist.len() {
            let k = if reverse { dist.len() - 1 - i } else { i };
            if dist[k] == 0 {
                continue;
            }
            let x = i % cols;
            let prev = |n: usize| if reverse { dist[k + n] } else { dist[k - n] };
            let mut d = dist[k];
            if x > 0 {
                d = d.min(prev(1).saturating_add(1));
            }
            if i >= cols {
                d = d.min(prev(cols).saturating_add(1));
                if x > 0 {
                    d = d.min(prev(cols + 1).saturating_add(1));
                }
                if x + 1 < cols {
                    d = d.min(prev(cols - 1).saturating_add(1));
                }
            }
            dist[k] = d;
        }
    }
    (dist, bounds)
}

// Inverse camera rays intersect a unit box in object space. Each of the
// six faces has its own oriented UV basis, including the back and bottom.
fn cube(data: &mut [u8], w: usize, h: usize, [rx, ry, rz, fov]: [f32; 4], zoom: f32, depth: f32) {
    project(data, w, h, [rx, ry, rz, fov], zoom, depth, false)
}
fn project(
    data: &mut [u8],
    w: usize,
    h: usize,
    [rx, ry, rz, fov]: [f32; 4],
    zoom: f32,
    depth: f32,
    local: bool,
) {
    let src = data.to_vec();
    let rotate = |mut p: Vector3| {
        for (ax, a) in [(Vector3::BACK, rz), (Vector3::UP, ry), (Vector3::RIGHT, rx)] {
            p = p.rotated(ax, -a.to_radians());
        }
        p
    };
    let origin = rotate(Vector3::new(0., 0., 4.));
    let focal = zoom.clamp(0.01, 10.) * 0.5 * w.min(h) as f32
        / (0.5 * fov.clamp(15., 130.).to_radians()).tan();
    let (dx, dy, center) = (
        rotate(Vector3::RIGHT)
            * if local {
                w.min(h) as f32 / w as f32
            } else {
                1.
            },
        rotate(Vector3::DOWN)
            * if local {
                w.min(h) as f32 / h as f32
            } else {
                1.
            },
        rotate(Vector3::FORWARD) * focal,
    );
    let light = rotate(Vector3::new(-0.4, 0.65, 0.8).normalized());
    // Bound the work by the projection of the eight corners. The camera
    // stays outside the bounding sphere even at maximum extrusion.
    let z = if depth > 0. { depth } else { 1. };
    let (dist, [x0, y0, x1, y1]) = if depth > 0. {
        extrusion_distances(&src, w, h)
    } else {
        (Vec::new(), [0, 0, w, h])
    };
    data.fill(0);
    if x1 == 0 {
        return;
    }
    let bounds = |axis: Vector3, n: usize| {
        let (mut lo, mut hi) = (n, 0);
        for x in [
            2. * x0 as f32 / w as f32 - 1.,
            2. * x1.min(w) as f32 / w as f32 - 1.,
        ] {
            for y in [
                1. - 2. * y0 as f32 / h as f32,
                1. - 2. * y1.min(h) as f32 / h as f32,
            ] {
                for zz in [-z, z] {
                    let p = Vector3::new(x, y, zz) - origin;
                    let v = n as f32 * 0.5
                        + p.dot(axis) * focal * focal
                            / (p.dot(center) * if local { axis.length_squared() } else { 1. });
                    lo = lo.min((v - 1.) as usize);
                    hi = hi.max(((v + 2.) as usize).min(n));
                }
            }
        }
        (lo, hi)
    };
    let (left, right) = bounds(dx, w);
    let (top, bottom) = bounds(dy, h);
    if left >= right || top >= bottom {
        return;
    }
    let shade = [light.x, light.y, light.z].map(|l| [l, -l].map(|v| 0.57 + 0.43 * v.max(0.)));
    let table = |scale: f32| std::array::from_fn::<_, 256, _>(|i| byte(i as f32 * scale));
    let sides = table(0.62);
    let shades = shade.map(|pair| pair.map(table));
    let render = |start: usize, strip: &mut [u8]| {
        for (row, line) in strip.chunks_exact_mut(4 * w).enumerate() {
            let sy = (start + row) as f32 + 0.5 - h as f32 * 0.5;
            for (col, out) in line[left * 4..right * 4].chunks_exact_mut(4).enumerate() {
                let sx = (left + col) as f32 + 0.5 - w as f32 * 0.5;
                // Scalar arithmetic avoids calling Godot vector operators for every ray.
                let rx = center.x + dx.x * sx + dy.x * sy;
                let ry = center.y + dx.y * sx + dy.y * sy;
                let rz = center.z + dx.z * sx + dy.z * sy;
                let mut near = 0.;
                let mut far = f32::INFINITY;
                let mut face = 0;
                let mut negative = false;
                for (axis, (o, r, extent)) in
                    [(origin.x, rx, 1.), (origin.y, ry, 1.), (origin.z, rz, z)]
                        .into_iter()
                        .enumerate()
                {
                    if r.abs() < 1e-7 {
                        if o.abs() > extent {
                            far = -1.;
                        }
                        continue;
                    }
                    let a = (-extent - o) / r;
                    let b = (extent - o) / r;
                    if a.min(b) > near {
                        near = a.min(b);
                        face = axis;
                        negative = r > 0.;
                    }
                    far = far.min(a.max(b));
                }
                if near >= far {
                    continue;
                }
                if depth > 0. {
                    let steps =
                        (((far - near) * (rx.abs() * w as f32 + ry.abs() * h as f32)).ceil()
                            as usize)
                            .clamp(1, 512);
                    let stride =
                        (far - near) * (rx.abs() * w as f32).max(ry.abs() * h as f32) * 0.5
                            / steps as f32;
                    let mut j = 0;
                    while j <= steps {
                        let t = near + (far - near) * j as f32 / steps as f32;
                        let x = origin.x + rx * t;
                        let y = origin.y + ry * t;
                        let u = ((x + 1.) * 0.5 * w as f32) as usize;
                        let v = ((1. - y) * 0.5 * h as f32) as usize;
                        // Once moving away from the occupied blocks a ray can never hit.
                        if (u < x0 && rx <= 0.)
                            || (u >= x1 && rx >= 0.)
                            || (v < y0 && ry >= 0.)
                            || (v >= y1 && ry <= 0.)
                        {
                            break;
                        }
                        if u >= w || v >= h {
                            j += 1;
                            continue;
                        }
                        let index = 4 * (v * w + u);
                        let color = &src[index..index + 4];
                        if color[3] != 0 {
                            out.copy_from_slice(color);
                            if j > 0 || face != 2 {
                                for c in &mut out[..3] {
                                    *c = sides[*c as usize]
                                }
                            }
                            break;
                        }
                        // Stay one pixel short of the boundary to cover rounding at grazing angles.
                        let d = dist[v / 8 * w.div_ceil(8) + u / 8];
                        if stride < 1e-6 {
                            break;
                        }
                        j += if d < 2 {
                            1
                        } else {
                            (((d - 1) as f32 * 8. - 1.) / stride).clamp(1., 513.) as usize
                        };
                    }
                    continue;
                }
                let x = origin.x + rx * near;
                let y = origin.y + ry * near;
                let z = origin.z + rz * near;
                let sign = if negative { -1. } else { 1. };
                let (u, v) = match face {
                    0 => (-sign * z, -y),
                    1 => (x, sign * z),
                    _ => (sign * x, -y),
                };
                let coord = |v: f32, n: usize| (((v + 1.) * 0.5 * n as f32) as usize).min(n - 1);
                let k = (coord(v, h) * w + coord(u, w)) * 4;
                out.copy_from_slice(&src[k..k + 4]);
                for ch in &mut out[..3] {
                    *ch = shades[face][negative as usize][*ch as usize];
                }
            }
        }
    };
    let rows = &mut data[top * 4 * w..bottom * 4 * w];
    let workers = ((right - left) * (bottom - top) / 65536)
        .clamp(1, 8)
        .min(std::thread::available_parallelism().map_or(1, usize::from));
    if workers == 1 {
        render(top, rows);
    } else {
        let chunk = (bottom - top).div_ceil(workers);
        std::thread::scope(|scope| {
            let render = &render;
            for (i, strip) in rows.chunks_mut(chunk * w * 4).enumerate() {
                scope.spawn(move || render(top + i * chunk, strip));
            }
        });
    }
}
// CPU adaptations of the five Godot Shaders techniques credited in rust/src/shader_credits.txt.
// Stitch masks and the time-stepped noise fields are generated procedurally.
fn spatial(data: &mut [u8], w: usize, h: usize, t: f32, id: usize, [a, b, c, d]: [f32; 4]) {
    let src = data.to_vec();
    let (sin, cos) = b.to_radians().sin_cos();
    let seed = (t * c.max(1.)).floor() as i32;
    if id == 7 {
        let mut edge = Effects {
            radius: (a as usize).clamp(1, 64),
            rgba: [0, 0, 0, 255],
            ..Default::default()
        };
        let layer = src.clone();
        if b > 0. {
            edge.radius = (wave(a, t * b).round() as usize).clamp(1, 64);
        }
        edge.outline(data, w, h);
        for (i, p) in data.chunks_exact_mut(4).enumerate() {
            if layer[4 * i + 3] != 0 || p[3] == 0 {
                continue;
            }
            let phase = (i % w) as f32 / w as f32 + t * b * 0.33;
            for (k, ch) in p[..3].iter_mut().enumerate() {
                *ch = byte(128. + 127. * (phase * 6.2831855 + k as f32 * 2.094).cos());
            }
            if c > 0. && noise((i % w) as i32 / 3, (i / w) as i32 / 3, (t * 6.) as i32) < c / 100. {
                p.fill(0);
            }
        }
        return;
    }
    for (i, p) in data.chunks_exact_mut(4).enumerate() {
        let (x, y) = ((i % w) as f32, (i / w) as f32);
        match id {
            3 => {
                let s = a.max(2.);
                let (u, v) = ((x / s).fract(), (y / s).fract());
                let line = ((u - 0.5).abs() - 0.12 - v * 0.32).abs();
                let sy = (y / s).floor() * s + s * if v < (u - 0.5).abs() { -0.5 } else { 0.5 };
                let sample = pixel(
                    &src,
                    w,
                    h,
                    (((x / s).floor() + 0.5) * s).min((w - 1) as f32) as i32,
                    sy.clamp(0., (h - 1) as f32) as i32,
                );
                p.copy_from_slice(&sample);
                let intensity = (1. - line * 4.).clamp(0., 1.);
                let shade =
                    1. + b * 0.01 * (intensity * 1.25 - 0.95 + 0.13 * (u * 42. + v * 18.).sin());
                for ch in &mut p[..3] {
                    *ch = byte(*ch as f32 * shade);
                }
            }
            4 => {
                let scale = b.max(2.);
                let angle = field(x / scale, y / scale, seed) * std::f32::consts::TAU * 2.;
                let (s, c) = angle.sin_cos();
                p.copy_from_slice(&pixel(
                    &src,
                    w,
                    h,
                    (x + c * a).round() as i32,
                    (y + s * a).round() as i32,
                ));
            }
            5 => {
                let projection = (x / w as f32 - 0.5) * cos + (y / h as f32 - 0.5) * sin;
                let center = ((t * c + 0.5).rem_euclid(1.) - 0.5) * 1.8;
                let band = (1. - (projection - center).abs() / (a * 0.01).max(0.001)).clamp(0., 1.);
                for ch in &mut p[..3] {
                    *ch = byte(*ch as f32 + 2.55 * d * band * band);
                }
            }
            6 => {
                let n = field(x / 12., y / 12., seed);
                let r = (a + (n - 0.5) * b).max(1.);
                let mut edge = false;
                for (dx, dy) in [
                    (1., 0.),
                    (-1., 0.),
                    (0., 1.),
                    (0., -1.),
                    (0.71, 0.71),
                    (-0.71, 0.71),
                    (0.71, -0.71),
                    (-0.71, -0.71),
                ] {
                    let other = pixel(
                        &src,
                        w,
                        h,
                        (x + dx * r).round() as i32,
                        (y + dy * r).round() as i32,
                    );
                    if (p[3] > 32) != (other[3] > 32) || (p[3] > 32 && p[0].abs_diff(other[0]) > 64)
                    {
                        edge = true;
                        break;
                    }
                }
                if edge && n > 0.075 {
                    composite_pixel(p, [0.035, 0.03, 0.05], 0.5 + n * 0.5);
                }
            }
            _ => {}
        }
    }
}
fn adjust(data: &mut [u8], w: usize, h: usize, t: f32, id: usize, value: f32) {
    let a = value * 0.01;
    let (s, c) = value.to_radians().sin_cos();
    for (i, p) in data.chunks_exact_mut(4).enumerate() {
        if p[3] == 0 {
            continue;
        }
        let [r, g, b] = [p[0], p[1], p[2]].map(|v| v as f32);
        let l = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        let sepia = [
            0.393 * r + 0.769 * g + 0.189 * b,
            0.349 * r + 0.686 * g + 0.168 * b,
            0.272 * r + 0.534 * g + 0.131 * b,
        ];
        let mut rgb = [r, g, b];
        let hue = [g - b, b - r, r - g];
        for k in 0..3 {
            let x = rgb[k];
            rgb[k] = match id {
                8 => x + (255. - 2. * x) * a,
                9 => x + (l - x) * a,
                10 => x + (sepia[k] - x) * a,
                11 => x * c + hue[k] * s / 3f32.sqrt() + (r + g + b) * (1. - c) / 3.,
                12 => (x - 127.5) * (1. + a) + 127.5,
                13 => x + 255. * a,
                14 => l + (x - l) * (1. + a),
                15 => {
                    let n = value.round().clamp(2., 64.) - 1.;
                    (x * n / 255.).round() * 255. / n
                }
                16 => {
                    x + (noise((i % w) as i32, (i / w) as i32, (t * 24.) as i32) - 0.5) * a * 255.
                }
                17 => {
                    let dx = (i % w) as f32 / w as f32 - 0.5;
                    let dy = (i / w) as f32 / h as f32 - 0.5;
                    x * (1. - 2. * a * (dx * dx + dy * dy))
                }
                _ => x,
            };
            p[k] = byte(rgb[k]);
        }
    }
}

#[godot_api(secondary)]
impl PaintDocument {
    pub(crate) fn full_pass(&self) -> bool {
        self.state.layers.iter().any(Layer::needs_full_render)
    }
    #[func]
    fn filter_settings(&self) -> Array<Variant> {
        let f = &self.state.layers[self.state.selected].filters;
        let mut values = PackedFloat32Array::new();
        for p in &f.passes {
            values.push(p.id as f32);
            values.push(p.animate as f32);
            for v in p.values {
                values.push(v);
            }
        }
        let mut colors = PackedColorArray::new();
        for &[r, g, b] in &f.palette {
            colors.push(Color::from_rgba8(r, g, b, 255));
        }
        varray![f.basic as i32, &values.to_variant(), &colors.to_variant()]
    }
    #[func]
    fn layer_palette(&self) -> PackedColorArray {
        let i = self.state.selected;
        let mut l = self.state.layers[i].clone();
        l.filters = Filters::default();
        let area = (0, 0, self.width, self.height);
        let data = if l.folder {
            self.group_render(&l, &self.state.layers[self.first(i)..i], area)
        } else {
            self.layer_render(&l, area)
        };
        let mut out = PackedColorArray::new();
        for [r, g, b] in colors::palette(&data, 64, 0) {
            out.push(Color::from_rgba8(r, g, b, 255));
        }
        out
    }
    pub(crate) fn pack_shader(&self) -> Option<Arc<crate::formula::Shader>> {
        self.state.layers[self.state.selected]
            .filters
            .program
            .clone()
    }
    pub(crate) fn stage_pack_shader(&mut self, shader: Arc<crate::formula::Shader>) {
        self.begin_action();
        self.state.layers[self.state.selected].filters.program = Some(shader);
    }
    #[func]
    fn preview_filters(
        &mut self,
        _basic: i32,
        values: PackedFloat32Array,
        palette: PackedColorArray,
    ) {
        let mut f = Filters {
            program: self.state.layers[self.state.selected]
                .filters
                .program
                .clone(),
            gradient: self.state.layers[self.state.selected]
                .filters
                .gradient
                .clone(),
            basic: 0,
            ..Default::default()
        };
        for entry in values.as_slice().chunks_exact(6).take(COUNT) {
            let id = entry[0] as usize;
            if id >= COUNT || !entry.iter().all(|v| v.is_finite() && v.abs() <= 10000.) {
                return;
            }
            f.passes.push(Pass {
                id,
                animate: 0,
                values: entry[2..].try_into().unwrap(),
            });
        }
        for c in palette.as_slice().iter().take(64) {
            f.palette.push([c.r, c.g, c.b].map(|v| byte(v * 255.)));
        }
        self.begin_action();
        self.state.layers[self.state.selected].filters = f;
    }
}

// Each lane needs at most 257*255*255, which fits in a u32.
#[inline]
fn accumulate(sum: &mut [u32; 4], p: &[u8], add: bool) {
    let a = p[3] as u32;
    if a == 0 {
        return;
    }
    let rgba = [a * p[0] as u32, a * p[1] as u32, a * p[2] as u32, a];
    for i in 0..4 {
        if add {
            sum[i] += rgba[i]
        } else {
            sum[i] -= rgba[i]
        }
    }
}

#[inline]
fn blurred_pixel(p: &mut [u8], s: [u32; 4], diameter: u32) {
    if s[3] == 0 {
        p.fill(0);
        return;
    }
    for i in 0..3 {
        p[i] = (s[i] / s[3]) as u8
    }
    p[3] = (s[3] / diameter) as u8;
}

pub(super) fn bands(data: &mut [u8], w: usize, h: usize, run: impl Fn(usize, &mut [u8]) + Sync) {
    let workers = (w * h / 65536)
        .clamp(1, 8)
        .min(std::thread::available_parallelism().map_or(1, usize::from));
    if workers == 1 {
        return run(0, data);
    }
    let rows = h.div_ceil(workers);
    std::thread::scope(|scope| {
        let run = &run;
        for (index, chunk) in data.chunks_mut(4 * w * rows).enumerate() {
            scope.spawn(move || run(index * rows, chunk));
        }
    });
}

fn blur_axis(src: &[u8], dst: &mut [u8], w: usize, h: usize, r: usize, vertical: bool) {
    let diameter = (2 * r + 1) as u32;
    bands(dst, w, h, |start, chunk| {
        if !vertical {
            for (y, row) in chunk.chunks_exact_mut(4 * w).enumerate() {
                let input = &src[(start + y) * 4 * w..][..4 * w];
                let mut sum = [0; 4];
                for p in input.chunks_exact(4).take(r) {
                    accumulate(&mut sum, p, true)
                }
                for (x, p) in row.chunks_exact_mut(4).enumerate() {
                    if x + r < w {
                        accumulate(&mut sum, &input[4 * (x + r)..], true)
                    }
                    if x > r {
                        accumulate(&mut sum, &input[4 * (x - r - 1)..], false)
                    }
                    blurred_pixel(p, sum, diameter);
                }
            }
        } else {
            // Traverse adjacent pixels together instead of striding down each column.
            let mut sums = vec![[0; 4]; w];
            let update = |sums: &mut [[u32; 4]], y, add| {
                for (sum, p) in sums.iter_mut().zip(src[4 * w * y..].chunks_exact(4)) {
                    accumulate(sum, p, add)
                }
            };
            for y in start.saturating_sub(r)..(start + r).min(h) {
                update(&mut sums, y, true)
            }
            for (j, row) in chunk.chunks_exact_mut(4 * w).enumerate() {
                let y = j + start;
                if y + r < h {
                    update(&mut sums, y + r, true)
                }
                if j > 0 && y > r {
                    update(&mut sums, y - r - 1, false)
                }
                for (p, sum) in row.chunks_exact_mut(4).zip(&sums) {
                    blurred_pixel(p, *sum, diameter)
                }
            }
        }
    });
}

fn soften(data: &mut [u8], w: usize, h: usize, r: usize, strength: f32, glow: bool, mode: usize) {
    let mix = glow || strength != 100.;
    let original = if mix { data.to_vec() } else { Vec::new() };
    let mut scratch = vec![0; data.len()];
    if mode == 2 || mode == 3 {
        blur_axis(data, &mut scratch, w, h, r, mode == 3);
        data.copy_from_slice(&scratch);
    } else {
        for _ in 0..if mode == 1 { 2 } else { 1 } {
            blur_axis(data, &mut scratch, w, h, r, false);
            blur_axis(&scratch, data, w, h, r, true);
        }
    }
    if !mix {
        // A rounded-down alpha has no visible RGB contribution.
        for p in data.chunks_exact_mut(4) {
            if p[3] == 0 {
                p.fill(0)
            }
        }
        return;
    }
    let s = strength / 100.;
    bands(data, w, h, |start, chunk| {
        for (p, o) in chunk
            .chunks_exact_mut(4)
            .zip(original[start * w * 4..].chunks_exact(4))
        {
            if glow {
                if o[3] == 255 {
                    p.copy_from_slice(o);
                    continue;
                }
                p[3] = byte(p[3] as f32 * s);
                if o[3] != 0 {
                    composite_pixel(
                        p,
                        [o[0], o[1], o[2]].map(|v| v as f32 / 255.),
                        o[3] as f32 / 255.,
                    )
                }
            } else {
                let a = p[3] as f32 * s;
                let b = o[3] as f32 * (1. - s);
                for k in 0..3 {
                    p[k] = byte((p[k] as f32 * a + o[k] as f32 * b) / (a + b).max(0.001))
                }
                p[3] = byte(a + b)
            }
        }
    });
}
// Inspired by MightyMochiGames' 2D Cel / Toon v2. Estimate normals from the alpha relief.
fn toon(data: &mut [u8], w: usize, h: usize, angle: f32, depth: f32, threshold: f32, rim: f32) {
    let src = data.to_vec();
    let (sy, sx) = angle.to_radians().sin_cos();
    for (i, p) in data.chunks_exact_mut(4).enumerate() {
        if p[3] == 0 {
            continue;
        }
        let (x, y) = ((i % w) as i32, (i / w) as i32);
        let a = |dx, dy| pixel(&src, w, h, x + dx, y + dy)[3] as f32 / 255.;
        let nx = a(-1, 0) - a(1, 0);
        let ny = a(0, -1) - a(0, 1);
        let nz = 0.5f32;
        let inv_n = (nx * nx + ny * ny + nz * nz).sqrt().recip();
        let lx = sx + 1. - 2. * x as f32 / w as f32;
        let ly = sy + 1. - 2. * y as f32 / h as f32;
        let lz = depth.max(1.) / 50.;
        let inv_l = (lx * lx + ly * ly + lz * lz).sqrt().recip();
        let d = (nx * lx + ny * ly + nz * lz) * inv_n * inv_l;
        let factor = if d < threshold / 100. {
            0.32
        } else if d < 0.8 {
            0.68
        } else {
            1.
        };
        for c in &mut p[..3] {
            *c = byte(*c as f32 * factor + rim * 2.55 * (1. - nz * inv_n) * d.max(0.))
        }
    }
}
pub(super) fn transform_image(
    data: &mut [u8],
    w: usize,
    h: usize,
    x: f32,
    y: f32,
    scale: f32,
    rotation: f32,
) {
    let src = data.to_vec();
    let (cx, cy) = (w as f32 * 0.5, h as f32 * 0.5);
    let (sin, cos) = (-rotation.to_radians()).sin_cos();
    let factor = 100. / scale.max(1.);
    for (i, p) in data.chunks_exact_mut(4).enumerate() {
        let dx = (i % w) as f32 + 0.5 - x - cx;
        let dy = (i / w) as f32 + 0.5 - y - cy;
        let sx = (dx * cos - dy * sin) * factor + cx;
        let sy = (dx * sin + dy * cos) * factor + cy;
        p.copy_from_slice(&pixel(&src, w, h, sx.floor() as i32, sy.floor() as i32));
    }
}

#[cfg(test)]
mod extrusion_tests {
    use super::*;

    #[test]
    fn distances_include_partial_blocks_and_thin_features() {
        let (w, h) = (133, 87);
        let mut data = vec![0; 4 * w * h];
        let points = [(3, 80), (132, 86), (56, 33), (100, 0)];
        for (x, y) in points {
            data[(y * w + x) * 4 + 3] = 1;
        }
        let (dist, bounds) = extrusion_distances(&data, w, h);
        assert_eq!(bounds, [0, 0, 136, 88]);
        let cols = w.div_ceil(8);
        for (i, d) in dist.iter().enumerate() {
            let expected = points
                .iter()
                .map(|(x, y)| (i % cols).abs_diff(x / 8).max((i / cols).abs_diff(y / 8)))
                .min()
                .unwrap();
            assert_eq!(*d as usize, expected);
        }
    }

    #[test]
    fn transparent_extrusion_stays_empty() {
        let mut data = vec![0; 4 * 65 * 103];
        cube(&mut data, 65, 103, [30., 75., -25., 55.], 1.5, 0.6);
        assert!(data.iter().all(|&v| v == 0));
    }
}
