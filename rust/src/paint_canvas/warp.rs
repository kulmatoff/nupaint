use super::*;
use crate::fill_preview::Rows;

pub const PUSH: i32 = 17;
pub const EXPAND: i32 = 18;
pub const PINCH: i32 = 19;
pub const CW: i32 = 20;
pub const CCW: i32 = 21;
pub const WARP_NAMES: [&str; 5] = [
    "Push",
    "Expand",
    "Pinch",
    "Twirl clockwise",
    "Twirl counterclockwise",
];

pub(super) fn sample(rows: &Rows, p: Vector2) -> [u8; 4] {
    let x = p.x.clamp(0., (rows[0].len() / 4 - 1) as f32);
    let y = p.y.clamp(0., (rows.len() - 1) as f32);
    let mut sum = [0f32; 4];
    for (sy, wy) in [
        (y.floor() as usize, 1. - y.fract()),
        (y.ceil() as usize, y.fract()),
    ] {
        for (sx, wx) in [
            (x.floor() as usize, 1. - x.fract()),
            (x.ceil() as usize, x.fract()),
        ] {
            let src = &rows[sy][sx * 4..sx * 4 + 4];
            let a = src[3] as f32 * wx * wy;
            for k in 0..3 {
                sum[k] += a * src[k] as f32;
            }
            sum[3] += a;
        }
    }
    let mut out = [0; 4];
    out[3] = sum[3].round() as u8;
    if out[3] != 0 {
        for k in 0..3 {
            out[k] = (sum[k] / sum[3]).round() as u8;
        }
    }
    out
}

fn push_dynamics(diameter: f32) -> (f32, f32) {
    // Bound the distance between updates and reduce the pull of wide brushes.
    let spacing = (diameter * 0.12).clamp(1., 4.);
    let gain = (64. / diameter.max(64.)).sqrt();
    (spacing, gain)
}

impl PaintCanvas {
    pub(super) fn warp_to(&mut self, point: Vector2, finish: bool) {
        let distance = point.distance_to(self.warp_last);
        if distance < 0.01 {
            return;
        }
        let spacing = if self.tool == PUSH {
            push_dynamics(self.brush_size).0
        } else {
            (self.brush_size * 0.12).max(1.)
        };
        let step = (point - self.warp_last) * (spacing / distance);
        for _ in 0..(distance / spacing) as usize {
            self.warp_last += step;
            self.warp_dab(self.warp_last, step, 1.);
        }
        let rest = point - self.warp_last;
        if finish && rest.length() > 0.01 {
            self.warp_dab(point, rest, rest.length() / spacing);
            self.warp_last = point;
        }
    }

    pub(super) fn warp_dab(&mut self, center: Vector2, delta: Vector2, strength: f32) {
        self.warp_single(center, delta, strength);
        if let Some(axis) = self.axis {
            let other = axis.reflect(center);
            if other.distance_to(center) > 0.01 {
                let tool = self.tool;
                self.tool = match tool {
                    CW => CCW,
                    CCW => CW,
                    _ => tool,
                };
                self.warp_single(other, other - axis.reflect(center - delta), strength);
                self.tool = tool;
            }
        }
    }
    fn warp_single(&mut self, center: Vector2, delta: Vector2, strength: f32) {
        let delta = if self.tool == PUSH {
            delta * push_dynamics(self.brush_size).1
        } else {
            delta
        };
        let r = (self.brush_size * 0.5).max(1.);
        let x0 = ((center.x - r).floor() as i32).max(0);
        let y0 = ((center.y - r).floor() as i32).max(0);
        let x1 = ((center.x + r).ceil() as i32).min(self.width);
        let y1 = ((center.y + r).ceil() as i32).min(self.height);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let rect = Rect2i::new(Vector2i::new(x0, y0), Vector2i::new(x1 - x0, y1 - y0));
        let rows = self.edit_rows();
        let mut data = PackedByteArray::new();
        data.resize(((x1 - x0) * (y1 - y0) * 4) as usize);
        let dst = data.as_mut_slice();
        for y in y0..y1 {
            for x in x0..x1 {
                let p = Vector2::new(x as f32, y as f32);
                let d = p + Vector2::splat(0.5) - center;
                let t = (1. - d.length_squared() / (r * r)).max(0.);
                let falloff = t * t * (1. - self.brush_softness + self.brush_softness * t);
                let a = falloff * strength;
                let offset = match self.tool {
                    PUSH => -delta * falloff,
                    EXPAND => -d * (0.25 * a),
                    PINCH => d * (0.25 * a),
                    CW | CCW => d.rotated(if self.tool == CW { -0.35 * a } else { 0.35 * a }) - d,
                    _ => Vector2::ZERO,
                };
                let i = (((y - y0) * (x1 - x0) + x - x0) * 4) as usize;
                if t == 0. {
                    dst[i..i + 4]
                        .copy_from_slice(&rows[y as usize][x as usize * 4..x as usize * 4 + 4]);
                } else {
                    dst[i..i + 4].copy_from_slice(&sample(&rows, p + offset));
                }
            }
        }
        drop(rows);
        if self.mask_paint {
            self.document
                .bind_mut()
                .write_mask(rect, data, &self.selection.mask);
        } else {
            self.document
                .bind_mut()
                .write_region(rect, data, &self.selection.mask);
        }
        self.invalidate_region(rect);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    #[test]
    fn large_push_is_gentle_and_frequent() {
        let (spacing, gain) = push_dynamics(512.);
        assert!(spacing <= 4. && gain * spacing < 1.5);
        assert_eq!(push_dynamics(25.), (3., 1.));
    }
    #[test]
    fn interpolation_respects_transparency_and_canvas_bounds() {
        let rows: Rows = Arc::new(vec![Arc::from([255, 0, 0, 255, 0, 0, 255, 0])]);
        assert_eq!(sample(&rows, Vector2::new(0.5, 0.)), [255, 0, 0, 128]);
        assert_eq!(sample(&rows, Vector2::new(-4., 0.)), [255, 0, 0, 255]);
    }
}
