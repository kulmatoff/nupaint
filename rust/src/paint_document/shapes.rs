use super::*;

#[derive(Clone, Copy)]
struct Point {
    x: f32,
    y: f32,
    r: f32,
}

fn draw(
    size: [usize; 2],
    path: &[Point],
    closed: bool,
    fill: [f32; 4],
    stroke: [f32; 4],
) -> Vec<u8> {
    let [w, h] = size;
    let mut pixels = vec![0; w * h * 4];
    if path.len() < 2 {
        return pixels;
    }
    let edges = || {
        path.iter()
            .zip(path.iter().cycle().skip(1))
            .take(path.len() - usize::from(!closed))
    };
    if closed && fill[3] > 0. {
        let mut crossings = Vec::new();
        for y in 0..h {
            let py = y as f32 + 0.5;
            crossings.clear();
            for (a, b) in edges() {
                if (a.y > py) != (b.y > py) {
                    crossings.push(a.x + (py - a.y) * (b.x - a.x) / (b.y - a.y));
                }
            }
            crossings.sort_unstable_by(f32::total_cmp);
            for pair in crossings.chunks_exact(2) {
                let lo = (pair[0] - 0.5).ceil() as usize;
                let hi = ((pair[1] - 0.5).ceil() as usize).min(w);
                for x in lo..hi {
                    let k = 4 * (y * w + x);
                    composite_pixel(&mut pixels[k..k + 4], [fill[0], fill[1], fill[2]], fill[3]);
                }
            }
        }
    }
    if stroke[3] <= 0. {
        return pixels;
    }
    // Union the coverage before compositing so translucent joints don't darken.
    let mut mask = vec![0u8; w * h];
    for (a, b) in edges() {
        let pad = a.r.max(b.r) + 1.;
        let dx = b.x - a.x;
        let dy = b.y - a.y;
        let inv = 1. / (dx * dx + dy * dy).max(1e-10);
        let top = (a.y.min(b.y) - pad) as usize;
        let bottom = ((a.y.max(b.y) + pad).ceil() as usize).min(h);
        for y in top..bottom {
            let py = y as f32 + 0.5 - a.y;
            let at = |t: f32| a.x + dx * t.clamp(0., 1.);
            let (l, r) = if dy.abs() < 1e-6 {
                (a.x, b.x)
            } else {
                (at((py - pad) / dy), at((py + pad) / dy))
            };
            for x in (l.min(r) - pad) as usize..((l.max(r) + pad).ceil() as usize).min(w) {
                let px = x as f32 + 0.5 - a.x;
                let t = ((px * dx + py * dy) * inv).clamp(0., 1.);
                let dist = ((px - t * dx).powi(2) + (py - t * dy).powi(2)).sqrt();
                let coverage = (a.r + (b.r - a.r) * t + 0.5 - dist).clamp(0., 1.);
                let m = &mut mask[y * w + x];
                *m = (*m).max((coverage * 255.).round() as u8);
            }
        }
    }
    for (p, m) in pixels.chunks_exact_mut(4).zip(mask) {
        if m != 0 {
            composite_pixel(
                p,
                [stroke[0], stroke[1], stroke[2]],
                stroke[3] * m as f32 / 255.,
            )
        }
    }
    pixels
}

#[godot_api(secondary)]
impl PaintDocument {
    #[func]
    fn draw_shape(
        size: Vector2i,
        transform: Transform2D,
        kind: i32,
        points: PackedVector2Array,
        widths: PackedFloat32Array,
        fill: Color,
        stroke: Color,
    ) -> PackedByteArray {
        Self::draw_projected_shape(
            size,
            transform,
            kind,
            points,
            widths,
            fill,
            stroke,
            Rect2::default(),
            PackedVector2Array::new(),
        )
    }
    #[func]
    fn draw_projected_shape(
        size: Vector2i,
        transform: Transform2D,
        kind: i32,
        points: PackedVector2Array,
        widths: PackedFloat32Array,
        fill: Color,
        stroke: Color,
        rect: Rect2,
        quad: PackedVector2Array,
    ) -> PackedByteArray {
        if size.x < 1
            || size.y < 1
            || size.x > crate::MAX_DIMENSION
            || size.y > crate::MAX_DIMENSION
            || points.len() < 2
        {
            return PackedByteArray::new();
        }
        let pts = points.as_slice();
        let (a, b) = (pts[0], pts[1]);
        let scale = transform.determinant().abs().sqrt();
        let mut path = Vec::new();
        let mut add = |x: f32, y: f32, i: usize| {
            // Widths are canvas pixels. Only the path follows the transform.
            let radius = widths
                .as_slice()
                .get(i)
                .or(widths.as_slice().first())
                .copied()
                .unwrap_or(1.)
                * 0.5;
            path.push(Point {
                x: transform.a.x * x + transform.b.x * y + transform.origin.x,
                y: transform.a.y * x + transform.b.y * y + transform.origin.y,
                r: radius.clamp(0., 8192.),
            });
        };
        match kind {
            0 => {
                for (x, y) in [(a.x, a.y), (b.x, a.y), (b.x, b.y), (a.x, b.y)] {
                    add(x, y, 0)
                }
            }
            1 => {
                let (rx, ry) = ((b.x - a.x) * 0.5, (b.y - a.y) * 0.5);
                let n = ((rx.abs().max(ry.abs()) * scale).sqrt() * 8.).clamp(32., 1024.) as usize;
                for i in 0..n {
                    let (s, c) = (i as f32 * std::f32::consts::TAU / n as f32).sin_cos();
                    add(a.x + rx * (1. + c), a.y + ry * (1. + s), 0);
                }
            }
            _ => {
                for (i, p) in pts.iter().enumerate() {
                    add(p.x, p.y, i)
                }
            }
        }
        if let Ok(q) = <[Vector2; 4]>::try_from(quad.as_slice())
            && rect.size.x > 0.
            && rect.size.y > 0.
        {
            for point in &mut path {
                let p = Vector2::new(point.x, point.y);
                let dest = animation::project(rect, q, p);
                if !dest.is_finite() {
                    return PackedByteArray::new();
                }
                point.x = dest.x;
                point.y = dest.y;
            }
        }
        let rgba = |c: Color| [c.r, c.g, c.b, c.a];
        draw(
            [size.x as usize, size.y as usize],
            &path,
            kind != 2,
            rgba(fill),
            rgba(stroke),
        )
        .as_slice()
        .into()
    }
}

#[test]
fn tapered_line_has_no_fill_or_double_alpha() {
    let p = |x, r| Point { x, y: 10.5, r };
    let data = draw(
        [32, 24],
        &[p(3., 1.), p(15., 3.), p(27., 5.)],
        false,
        [1.; 4],
        [1., 0., 0., 0.5],
    );
    let a = |x: usize, y: usize| data[4 * (32 * y + x) + 3];
    assert_eq!(a(3, 13), 0);
    assert_eq!(a(27, 13), 128);
    assert_eq!(a(15, 10), 128);
}

impl PaintDocument {
    pub(crate) fn is_shape(&self, i: usize) -> bool {
        self.state.layers[i].options.source.starts_with('S')
    }
    pub(crate) fn selected_shape(&self) -> bool {
        self.is_shape(self.state.selected)
    }

    // Placement, style and geometry share a single undo step. The layer's
    // bitmap is always the untransformed fallback, never the next input.
    pub(crate) fn stage_shape(
        &mut self,
        name: Option<String>,
        source: String,
        pixels: PackedByteArray,
        retro: bool,
    ) -> bool {
        if !source.starts_with('S')
            || source.len() > studio::MAX_CONFIG
            || pixels.len() != self.width * self.height * 4
        {
            return false;
        }
        if name.is_none() && !self.selected_shape() {
            return false;
        }
        self.begin_action();
        if let Some(name) = name {
            self.insert_empty(self.unique(name, None));
        }
        let i = self.state.selected;
        let count = self.state.layers.len();
        let layer = &mut self.state.layers[i];
        let initial = self.pending.as_ref().unwrap();
        if retro {
            studio::set_retro(layer);
        } else if initial.layers.len() == count {
            let old = &initial.layers[i];
            layer.filters = old.filters.clone();
            layer.fx = old.fx;
            layer.options.params = old.options.params.clone();
            layer.options.bypass = old.options.bypass;
        } else {
            layer.filters = Filters::default();
            layer.fx = Effects::default();
            layer.options.params.clear();
        }
        layer.options.source = source.into();
        self.set_layer_pixels(pixels);
        true
    }

    pub(super) fn raster_shape(&mut self, i: usize) {
        let time = self.state.time;
        let l = &self.state.layers[i];
        let track = &l.options.track;
        let animated = !track.poses.is_empty() || track.wave[..3] != [0.; 3];
        let render = |frame| {
            let pixels = self.geometry_pixels(l, (0, 0, self.width, self.height), frame);
            Arc::new(
                pixels
                    .chunks_exact(4 * self.width)
                    .map(Arc::from)
                    .collect::<Vec<_>>(),
            )
        };
        let mut frames = std::collections::BTreeMap::new();
        if animated {
            let end = time.count.max(l.animation_end());
            for f in 0..end {
                frames.insert(f, render(f));
            }
        }
        let pixels = frames
            .get(&time.frame)
            .cloned()
            .unwrap_or_else(|| render(time.frame));
        let l = &mut self.state.layers[i];
        l.pixels = pixels;
        let track = &mut l.options.track;
        track.cels = frames;
        track.rect = None;
        track.base = REST;
        track.poses.clear();
        track.curves.retain(|&(id, _), _| id != 1);
        track.wave = [0., 0., 0., 24., 0.];
    }
}
