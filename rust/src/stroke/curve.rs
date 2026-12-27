use super::*;

impl Stroke {
    pub(super) fn rasterize_curve(
        &mut self,
        pixels: &mut [u8],
        p0: Point,
        p1: Point,
        p2: Point,
        p3: Point,
    ) {
        let d01 = p0.distance(p1).sqrt().max(0.001);
        let d12 = p1.distance(p2).sqrt().max(0.001);
        let d23 = p2.distance(p3).sqrt().max(0.001);

        let m1 = if p0 == p1 {
            p2.sub(p1)
        } else {
            p1.sub(p0)
                .mul(1.0 / d01)
                .sub(p2.sub(p0).mul(1.0 / (d01 + d12)))
                .add(p2.sub(p1).mul(1.0 / d12))
                .mul(d12)
        };

        let m2 = if p2 == p3 {
            p2.sub(p1)
        } else {
            p2.sub(p1)
                .mul(1.0 / d12)
                .sub(p3.sub(p1).mul(1.0 / (d12 + d23)))
                .add(p3.sub(p2).mul(1.0 / d23))
                .mul(d12)
        };

        let b0 = p1;
        let b1 = p1.add(m1.mul(1.0 / 3.0));
        let b2 = p2.sub(m2.mul(1.0 / 3.0));
        let b3 = p2;

        self.flatten_bezier(pixels, b0, b1, b2, b3, self.widths, 0);
    }

    pub(super) fn flatten_bezier(
        &mut self,
        pixels: &mut [u8],
        a: Point,
        b: Point,
        c: Point,
        d: Point,
        widths: [f32; 2],
        depth: u32,
    ) {
        const ERROR_SQUARED: f32 = 0.01;
        const MAX_DEPTH: u32 = 12;

        let error = distance_to_segment_squared(b, a, d).max(distance_to_segment_squared(c, a, d));

        if error <= ERROR_SQUARED || depth >= MAX_DEPTH {
            if self.uses_dabs() {
                self.paint_dabs(pixels, a, d);
            } else {
                self.rasterize_segment(pixels, a, d, widths);
            }
            return;
        }

        let ab = a.midpoint(b);
        let bc = b.midpoint(c);
        let cd = c.midpoint(d);

        let abc = ab.midpoint(bc);
        let bcd = bc.midpoint(cd);

        let center = abc.midpoint(bcd);

        let mid = (widths[0] + widths[1]) * 0.5;
        self.flatten_bezier(pixels, a, ab, abc, center, [widths[0], mid], depth + 1);

        self.flatten_bezier(pixels, center, bcd, cd, d, [mid, widths[1]], depth + 1);
    }
}

#[inline]
fn distance_to_segment_squared(p: Point, a: Point, b: Point) -> f32 {
    let ab = b.sub(a);
    let ap = p.sub(a);

    let length_sq = ab.length_squared();

    if length_sq <= 0.000001 {
        return ap.length_squared();
    }

    let t = ((ap.x * ab.x + ap.y * ab.y) / length_sq).clamp(0.0, 1.0);

    ap.sub(ab.mul(t)).length_squared()
}
