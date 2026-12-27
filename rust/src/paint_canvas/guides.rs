use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Axis {
    pub center: Vector2,
    pub angle: f32,
}
impl Axis {
    pub fn reflect(self, p: Vector2) -> Vector2 {
        let normal = Vector2::RIGHT.rotated(self.angle);
        p - normal * (2. * (p - self.center).dot(normal))
    }
    pub fn mirror_mask(self, mask: &mut [u8], w: usize) {
        let src = mask.to_vec();
        let h = src.len() / w;
        let normal = Vector2::RIGHT.rotated(self.angle);
        let step = Vector2::RIGHT - normal * (2. * normal.x);
        for y in 0..h {
            let p = self.reflect(Vector2::new(0.5, y as f32 + 0.5));
            for x in 0..w {
                let q = p + step * x as f32;
                if q.x >= 0. && q.y >= 0. && q.x < w as f32 && q.y < h as f32 {
                    mask[y * w + x] |= src[q.y as usize * w + q.x as usize];
                }
            }
        }
    }
}

#[godot_api(secondary)]
impl PaintCanvas {
    #[func]
    pub fn set_symmetry(&mut self, on: bool, center: Vector2, angle: f32) {
        self.finish_interaction();
        self.axis = on.then_some(Axis {
            center: center.clamp(
                Vector2::ZERO,
                Vector2::new(self.width as f32, self.height as f32),
            ),
            angle: angle.to_radians(),
        });
        self.guide_drag = 0;
        self.base_mut().queue_redraw();
    }
    #[func]
    pub fn symmetry_settings(&self) -> Array<Variant> {
        let axis = self.axis.unwrap_or(Axis {
            center: Vector2::new(self.width as f32, self.height as f32) * 0.5,
            angle: 0.,
        });
        varray![
            self.axis.is_some(),
            axis.center,
            axis.angle.to_degrees(),
            self.repeats as i32
        ]
    }
    #[func]
    pub fn set_repeats(&mut self, bits: i32) {
        self.repeats = bits as u8;
        self.resize_canvas();
        self.base_mut().queue_redraw();
    }
    fn handles(&self, a: Axis) -> (Vector2, Vector2) {
        let c = self.screen_position(a.center);
        let dir = (self.screen_position(a.center + Vector2::UP.rotated(a.angle)) - c).normalized();
        (
            c,
            c + dir * (self.canvas_rect.size.y * 0.38).clamp(26., 130.),
        )
    }
    pub(super) fn guide_press(&mut self, event: &InputEventMouseButton) -> bool {
        let Some(a) = self.axis else {
            return false;
        };
        if !event.is_pressed() {
            return std::mem::take(&mut self.guide_drag) != 0;
        }
        let (c, t) = self.handles(a);
        let p = event.get_position();
        self.guide_drag = if p.distance_to(t) < 10. {
            2
        } else if p.distance_to(c) < 8. {
            1
        } else {
            0
        };
        self.guide_drag != 0
    }
    pub(super) fn move_guide(&mut self, p: Vector2, snap: bool) {
        let point = self.image_position(p);
        if let Some(a) = &mut self.axis {
            if self.guide_drag == 1 {
                a.center = point.clamp(
                    Vector2::ZERO,
                    Vector2::new(self.width as f32, self.height as f32),
                );
            } else {
                let angle = (point - a.center).angle() + std::f32::consts::FRAC_PI_2;
                let step = std::f32::consts::PI / 12.;
                a.angle = if snap {
                    (angle / step).round() * step
                } else {
                    angle
                };
            }
        }
        self.base_mut().queue_redraw();
    }
    pub(super) fn draw_guide(&mut self) {
        let Some(a) = self.axis else {
            return;
        };
        let (c, t) = self.handles(a);
        let d = (t - c).normalized();
        let mut low = f32::NEG_INFINITY;
        let mut high = f32::INFINITY;
        let rect = self.canvas_rect;
        for (start, len, origin, slope) in [
            (rect.position.x, rect.size.x, c.x, d.x),
            (rect.position.y, rect.size.y, c.y, d.y),
        ] {
            if slope.abs() > 0.00001 {
                let l = (start - origin) / slope;
                let r = (start + len - origin) / slope;
                low = low.max(l.min(r));
                high = high.min(l.max(r));
            }
        }
        let cyan = Color::from_rgb(0.25, 0.84, 1.);
        let p = c + d * low;
        let q = c + d * high;
        self.base_mut()
            .draw_line_ex(p, q, Color::from_rgba(0., 0., 0., 0.48))
            .width(3.)
            .done();
        self.base_mut().draw_line(p, q, cyan);
        for point in [c, t] {
            self.base_mut().draw_circle(point, 8., BLACK);
            self.base_mut().draw_circle(point, 7., cyan);
            self.base_mut().draw_circle(point, 4., BLACK);
        }
        self.base_mut().draw_circle(c, 2., WHITE);
    }
    pub(super) fn draw_repeats(&mut self) {
        if self.repeats == 0 {
            return;
        }
        let canvas = self.canvas_rect;
        for (i, (dx, dy)) in [
            (-1, 0),
            (1, 0),
            (0, -1),
            (0, 1),
            (-1, -1),
            (1, -1),
            (-1, 1),
            (1, 1),
        ]
        .into_iter()
        .enumerate()
        {
            if self.repeats & (1 << i) == 0 {
                continue;
            }
            let area = Rect2::new(
                canvas.position + canvas.size * Vector2::new(dx as f32, dy as f32),
                canvas.size,
            );
            self.draw_checkerboard(area);
            self.draw_tiles(area, self.view_scale);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reflection_is_reversible() {
        let a = Axis {
            center: Vector2::new(5., 4.),
            angle: 0.,
        };
        let mut m = vec![0; 80];
        m[11] = 1;
        a.mirror_mask(&mut m, 10);
        assert_eq!(m[18], 1);
        let b = Axis { angle: 0.72, ..a };
        let p = Vector2::new(1., 2.);
        assert!(p.distance_to(b.reflect(b.reflect(p))) < 0.00001);
    }
}
