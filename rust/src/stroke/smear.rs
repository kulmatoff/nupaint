use super::*;

impl Stroke {
    pub(super) fn swab_dab(&mut self, pixels: &mut [u8], center: Point, bounds: [usize; 4]) {
        let [x0, y0, x1, y1] = bounds;
        self.load_rows(pixels, y0, y1);
        let radius = self.brush.diameter * 0.5 + 0.5;
        let inverse = 1.0 / (radius * radius);
        let softness = self.brush.softness;
        let weight = |x: usize, y: usize| {
            let dx = x as f32 + 0.5 - center.x;
            let dy = y as f32 + 0.5 - center.y;
            let w = (1.0 - (dx * dx + dy * dy) * inverse).max(0.0);
            w * w * (1.0 - softness + softness * w)
        };

        // Pick up premultiplied color before writing any pixels. A small
        // amount of the previous pickup carries through to the next dab.
        let mut pickup = [0.0f32; 4];
        let mut total = 0.0;
        for y in y0..y1 {
            for x in x0..x1 {
                let w = weight(x, y);
                if w == 0.0 {
                    continue;
                }
                let i = (y * self.width + x) * 4;
                let alpha = pixels[i + 3] as f32 * w;
                for c in 0..3 {
                    pickup[c] += pixels[i + c] as f32 * alpha;
                }
                pickup[3] += alpha;
                total += w;
            }
        }
        if total == 0.0 {
            return;
        }
        for c in 0..4 {
            pickup[c] /= total;
            if let Some(previous) = self.pickup {
                pickup[c] += 0.2 * (previous[c] - pickup[c]);
            }
        }
        self.pickup = Some(pickup);
        self.stats.tested_pixels += ((x1 - x0) * (y1 - y0)) as u64;
        for y in y0..y1 {
            for x in x0..x1 {
                let t = weight(x, y) * 0.22;
                if t == 0.0 {
                    continue;
                }
                let i = (y * self.width + x) * 4;
                let dst = &mut pixels[i..i + 4];
                let retained = dst[3] as f32 * (1.0 - t);
                let alpha = retained + pickup[3] * t;
                let mut out = [0; 4];
                out[3] = alpha.round() as u8;
                if out[3] != 0 {
                    for c in 0..3 {
                        out[c] = ((dst[c] as f32 * retained + t * pickup[c]) / alpha).round() as u8;
                    }
                }
                if dst != out {
                    dst.copy_from_slice(&out);
                    self.dirty.include(x, y);
                    self.stats.modified_pixels += 1;
                }
            }
        }
    }
}
