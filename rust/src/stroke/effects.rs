use super::*;

impl Stroke {
    pub(super) fn advance_effect(&mut self, pixels: &mut [u8], position: Point, finish: bool) {
        let interval = match self.brush.effect {
            Some(Effect::Smear) => 0.08,
            _ => 0.12,
        };
        let spacing = (self.brush.diameter * interval).max(1.0);
        let mut last = self.points[0];
        let distance = last.distance(position);
        let steps = (distance / spacing) as usize;
        if steps > 0 {
            let step = position.sub(last).mul(spacing / distance);
            for _ in 0..steps {
                let next = last.add(step);
                self.effect_dab(pixels, next);
                last = next;
            }
        }
        if finish && last.distance(position) >= 0.5 {
            self.effect_dab(pixels, position);
        }
        self.points[0] = last;
        self.points[1] = position;
    }

    pub(super) fn effect_dab(&mut self, pixels: &mut [u8], center: Point) {
        let radius = self.brush.diameter * 0.5;
        let outer = radius + 0.5;
        let feather = (radius * self.brush.softness).max(0.5) + 0.5;
        let x0 = (center.x - outer) as usize;
        let y0 = (center.y - outer) as usize;
        let x1 = ((center.x + outer).ceil() as usize).min(self.width);
        let y1 = ((center.y + outer).ceil() as usize).min(self.height);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        self.stats.segments += 1;
        if matches!(self.brush.effect, Some(Effect::Smear)) {
            self.swab_dab(pixels, center, [x0, y0, x1, y1]);
            return;
        }
        self.blur_dab(pixels, center, [x0, y0, x1, y1], outer, feather);
    }
}
