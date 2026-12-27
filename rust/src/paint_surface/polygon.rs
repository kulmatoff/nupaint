use super::*;

#[godot_api(secondary)]
impl PaintSurface {
    #[func]
    pub fn fill_polygon(&mut self, points: PackedVector2Array, color: Color) {
        self.load_all_rows();
        self.end_stroke();

        let points = points.as_slice();

        if points.len() < 3 || self.width == 0 || self.height == 0 {
            return;
        }

        const SUBPIXELS: usize = 8;

        let mut coverage = vec![0.0f32; self.width];
        let mut crossings = Vec::with_capacity(points.len());

        let ymin = points
            .iter()
            .map(|p| p.y)
            .fold(f32::INFINITY, f32::min)
            .floor()
            .clamp(0.0, self.height as f32) as usize;

        let ymax = points
            .iter()
            .map(|p| p.y)
            .fold(f32::NEG_INFINITY, f32::max)
            .ceil()
            .clamp(0.0, self.height as f32) as usize;

        for y in ymin..ymax {
            coverage.fill(0.0);

            let mut row_min = self.width;
            let mut row_max = 0;

            for sub in 0..SUBPIXELS {
                let sy = y as f32 + (sub as f32 + 0.5) / SUBPIXELS as f32;

                crossings.clear();

                for i in 0..points.len() {
                    let a = points[i];
                    let b = points[(i + 1) % points.len()];

                    if (a.y > sy) != (b.y > sy) {
                        crossings.push(a.x + (sy - a.y) * (b.x - a.x) / (b.y - a.y));
                    }
                }

                crossings.sort_by(f32::total_cmp);

                for pair in crossings.chunks_exact(2) {
                    let left = pair[0].clamp(0.0, self.width as f32);

                    let right = pair[1].clamp(0.0, self.width as f32);

                    let start = left.floor() as usize;
                    let end = right.ceil() as usize;

                    row_min = row_min.min(start);
                    row_max = row_max.max(end);

                    for x in start..end {
                        let area = (right.min(x as f32 + 1.0) - left.max(x as f32)).max(0.0);

                        coverage[x] += area / SUBPIXELS as f32;
                    }
                }
            }

            for x in row_min..row_max {
                let alpha = coverage[x] * color.a;

                if alpha <= 0.0 {
                    continue;
                }

                let offset = (y * self.width + x) * 4;

                composite_pixel(
                    &mut self.pixels[offset..offset + 4],
                    [color.r, color.g, color.b],
                    alpha,
                );
            }
        }
    }
}
