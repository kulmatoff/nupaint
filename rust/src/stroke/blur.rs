use super::*;
impl Stroke {
    pub(super) fn blur_dab(
        &mut self,
        pixels: &mut [u8],
        center: Point,
        bounds: [usize; 4],
        outer: f32,
        feather: f32,
    ) {
        let [x0, y0, x1, y1] = bounds;
        self.load_rows(pixels, y0.saturating_sub(1), y1 + 1);
        // Stage the output to avoid feeding writes back into the same dab.
        self.scratch.clear();
        for y in y0..y1 {
            for x in x0..x1 {
                let i = (y * self.width + x) * 4;
                let src = &pixels[i..i + 4];
                let distance = center.distance(Point::new(x as f32 + 0.5, y as f32 + 0.5));
                self.stats.tested_pixels += 1;
                if distance >= outer {
                    self.scratch.extend_from_slice(src);
                    continue;
                }
                let mut sum = [0u32; 4];
                let mut count = 0;
                let mut sample = |sx: usize, sy: usize| {
                    let j = (sy * self.width + sx) * 4;
                    let alpha = pixels[j + 3] as u32;
                    for c in 0..3 {
                        sum[c] += pixels[j + c] as u32 * alpha;
                    }
                    sum[3] += alpha;
                    count += 1;
                };
                for sy in y.saturating_sub(1)..=(y + 1).min(self.height - 1) {
                    for sx in x.saturating_sub(1)..=(x + 1).min(self.width - 1) {
                        sample(sx, sy);
                    }
                }
                let t = ((outer - distance) / feather).min(1.0);
                let weight = t * t * (3.0 - 2.0 * t);
                let old = src[3] as f32 * (1.0 - weight);
                let mix = weight / count as f32;
                let alpha = old + sum[3] as f32 * mix;
                let mut out = [0; 4];
                out[3] = alpha.round() as u8;
                if out[3] > 0 {
                    for c in 0..3 {
                        out[c] =
                            ((old * src[c] as f32 + sum[c] as f32 * mix) / alpha).round() as u8;
                    }
                }
                if src != out {
                    self.dirty.include(x, y);
                    self.stats.modified_pixels += 1;
                }
                self.scratch.extend_from_slice(&out);
            }
        }
        let stride = (x1 - x0) * 4;
        for (row, data) in self.scratch.chunks_exact(stride).enumerate() {
            let i = ((y0 + row) * self.width + x0) * 4;
            pixels[i..i + stride].copy_from_slice(data);
        }
    }
}
