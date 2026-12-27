use super::*;

impl Stroke {
    pub(super) fn accumulates(&self) -> bool {
        self.brush.buildup
            && !self.brush.erase
            && match self.tip {
                Tip::Round => self.brush.softness > 0.,
                Tip::Air | Tip::Custom(..) => true,
                _ => false,
            }
    }

    pub(super) fn uses_dabs(&self) -> bool {
        self.accumulates() || matches!(self.tip, Tip::Air | Tip::Custom(..))
    }

    pub(super) fn spacing(&self) -> f64 {
        let spacing = match self.tip {
            Tip::Custom(_, s) => s as f64 / 100.,
            Tip::Air => 0.07,
            _ => 0.1,
        };
        (self.brush.diameter as f64 * spacing).max(0.5)
    }

    pub(super) fn paint_dabs(&mut self, pixels: &mut [u8], start: Point, end: Point) {
        let length = start.distance(end) as f64;
        if length == 0.0 {
            return;
        }
        let spacing = self.spacing();
        let mut next = spacing - self.dab_distance;
        while next <= length {
            let point = start.add(end.sub(start).mul((next / length) as f32));
            self.rasterize_segment(pixels, point, point, [1.; 2]);
            next += spacing;
        }
        self.dab_distance = length + spacing - next;
    }

    pub(super) fn rasterize_segment(
        &mut self,
        pixels: &mut [u8],
        from: Point,
        to: Point,
        widths: [f32; 2],
    ) {
        if self.wrap {
            let (w, h) = (self.width as f32, self.height as f32);
            let radius = self.brush.diameter * 0.5 + 0.5;
            for j in ((-radius - from.y.max(to.y)) / h).ceil() as i32
                ..=((h + radius - from.y.min(to.y)) / h).floor() as i32
            {
                for i in ((-radius - from.x.max(to.x)) / w).ceil() as i32
                    ..=((w + radius - from.x.min(to.x)) / w).floor() as i32
                {
                    let delta = Point::new(i as f32 * w, j as f32 * h);
                    self.segment(pixels, from.add(delta), to.add(delta), widths);
                }
            }
        } else {
            self.segment(pixels, from, to, widths)
        }
    }
    fn segment(&mut self, pixels: &mut [u8], from: Point, to: Point, widths: [f32; 2]) {
        let snap = |p: Point| {
            if self.pencil {
                Point::new(p.x.floor() + 0.5, p.y.floor() + 0.5)
            } else {
                p
            }
        };
        let (from, to) = (snap(from), snap(to));
        self.stats.segments += 1;

        let radius = self.brush.diameter * 0.5;
        let outer = radius + 0.5;

        let feather = (radius * self.brush.softness).max(0.5);

        let inner = (radius - feather).max(0.0);

        let inner_sq = inner * inner;
        let outer_sq = outer * outer;

        let inverse_feather = 1.0 / (outer - inner);

        let x0 = (from.x.min(to.x) - outer)
            .floor()
            .clamp(0.0, self.width as f32) as usize;

        let y0 = (from.y.min(to.y) - outer)
            .floor()
            .clamp(0.0, self.height as f32) as usize;

        let x1 = (from.x.max(to.x) + outer)
            .ceil()
            .clamp(0.0, self.width as f32) as usize;

        let y1 = (from.y.max(to.y) + outer)
            .ceil()
            .clamp(0.0, self.height as f32) as usize;

        self.load_rows(pixels, y0, y1);
        let buildup = self.accumulates();
        let delta = to.sub(from);
        let length_sq = delta.length_squared();

        let inverse_length = if length_sq > 0.000001 {
            1.0 / length_sq
        } else {
            0.0
        };

        for y in y0..y1 {
            let py = y as f32 + 0.5 - from.y;

            for x in x0..x1 {
                self.stats.tested_pixels += 1;

                let px = x as f32 + 0.5 - from.x;

                let t = ((px * delta.x + py * delta.y) * inverse_length).clamp(0.0, 1.0);

                let dx = px - delta.x * t;
                let dy = py - delta.y * t;

                let distance_sq = dx * dx + dy * dy;

                if distance_sq >= outer_sq {
                    continue;
                }

                let alpha = if self.tip == Tip::PressureInk {
                    let local_radius =
                        (radius * (widths[0] + (widths[1] - widths[0]) * t)).max(0.5);
                    let u = (local_radius + 0.5 - distance_sq.sqrt()).clamp(0., 1.);
                    (255. * u * u * (3. - 2. * u)).round() as u8
                } else if self.pencil {
                    if distance_sq > radius * radius {
                        continue;
                    }
                    255
                } else if distance_sq <= inner_sq {
                    255
                } else {
                    let u = ((distance_sq.sqrt() - inner) * inverse_feather).clamp(0.0, 1.0);

                    let smooth = u * u * (3.0 - 2.0 * u);

                    ((1.0 - smooth) * 255.0).round() as u8
                };

                let alpha = if let Tip::Custom(ref mask, _) = self.tip {
                    let coord = |d: f32| {
                        ((d / radius.max(0.5) + 1.) * 63.5).round().clamp(0., 127.) as usize
                    };
                    divide_255(alpha as u32 * mask[coord(dy) * 128 + coord(dx)] as u32) as u8
                } else if self.tip == Tip::Pencil {
                    // Anchor the paper grain to pixels. Curve subdivisions and
                    // repeated mouse events must never change the texture.
                    let grain = paper(x, y);
                    let tooth = paper(x / 3, y / 2);
                    let graphite = (0.08 + grain * 0.83 + tooth * 0.23).min(1.);
                    let edge = 1. - 0.36 * distance_sq / (outer_sq);
                    (alpha as f32 * graphite * edge).round() as u8
                } else if self.tip == Tip::Air {
                    (alpha as f32 * 0.32).round() as u8
                } else {
                    alpha
                };
                if alpha == 0 {
                    continue;
                }
                let index = y * self.width + x;

                if buildup {
                    // Taper the feather to compensate for overlapping dabs.
                    let flow = divide_255(alpha as u32 * alpha as u32) as u8;
                    if flow == 0 {
                        continue;
                    }
                    let offset = index * 4;
                    let dst = &mut pixels[offset..offset + 4];
                    let result = blend(dst.try_into().unwrap(), self.brush.color, flow, false);
                    if dst != result {
                        dst.copy_from_slice(&result);
                        self.dirty.include(x, y);
                        self.stats.modified_pixels += 1;
                    }
                    continue;
                }

                if alpha <= self.coverage[index] {
                    continue;
                }

                let offset = index * 4;

                if self.coverage[index] == 0 {
                    self.original[index].copy_from_slice(&pixels[offset..offset + 4]);

                    self.touched.push(index);
                }

                self.coverage[index] = alpha;

                let result = blend(
                    self.original[index],
                    self.brush.color,
                    alpha,
                    self.brush.erase,
                );

                pixels[offset..offset + 4].copy_from_slice(&result);

                self.dirty.include(x, y);
                self.stats.modified_pixels += 1;
            }
        }
    }
}

#[inline]
fn paper(x: usize, y: usize) -> f32 {
    let mut h =
        (x as u32).wrapping_mul(0x9e3779b1) ^ (y as u32).wrapping_mul(0x85ebca77) ^ 0xd1b54a35;
    h = (h ^ (h >> 16)).wrapping_mul(0x7feb352d);
    h = (h ^ (h >> 15)).wrapping_mul(0x846ca68b);
    (h >> 24) as f32 / 255.
}
