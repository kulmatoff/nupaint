use super::*;

// Shared with gradients.gd. Store the Godot-sampled ramp alongside editable
// stops so rendering and project loading never require a running scene tree.
const RAMP: usize = 18;
const STEPS: usize = 1024;
pub(crate) fn coord(data: &[u8], i: usize) -> f32 {
    f32::from_le_bytes(data[i..i + 4].try_into().unwrap())
}
pub(crate) fn valid(data: &[u8]) -> bool {
    data.len() > RAMP + 4 * (STEPS + 1)
        && data.len() <= 65536
        && data[0] < 4
        && data[1] < 3
        && (2..RAMP).step_by(4).all(|i| coord(data, i).abs() <= 10.)
}

#[godot_api(secondary)]
impl PaintDocument {
    pub(crate) fn has_gradient_data(&self) -> bool {
        !self.state.layers[self.state.selected]
            .filters
            .gradient
            .is_empty()
    }
    #[func]
    pub(crate) fn gradient_settings(&self) -> PackedByteArray {
        PackedByteArray::from(
            self.state.layers[self.state.selected]
                .filters
                .gradient
                .as_ref(),
        )
    }
    #[func]
    pub(crate) fn preview_gradient(&mut self, data: PackedByteArray) {
        if !data.is_empty() && !valid(data.as_slice()) {
            return;
        }
        self.begin_action();
        self.state.layers[self.state.selected].filters.gradient = data.as_slice().into();
    }
    pub(crate) fn paint_gradient(
        &mut self,
        data: &[u8],
        a: Vector2,
        b: Vector2,
        mask: &[u8],
        edit_mask: bool,
    ) {
        if !valid(data) || (!edit_mask && !self.active_visible()) {
            return;
        }
        let rect = Rect2i::from_components(0, 0, self.width as i32, self.height as i32);
        let mut pixels = if edit_mask {
            self.mask_region(rect)
        } else {
            self.active_pixels()
        };
        render(
            pixels.as_mut_slice(),
            self.width,
            data,
            Some((a, b)),
            mask,
            None,
        );
        self.begin_action();
        if edit_mask {
            self.write_mask(rect, pixels, mask);
        } else {
            self.set_layer_pixels(pixels);
        }
        self.commit_action();
    }
}

pub(super) fn render(
    pixels: &mut [u8],
    w: usize,
    data: &[u8],
    drag: Option<(Vector2, Vector2)>,
    mask: &[u8],
    shader: Option<([f32; 4], &[f32])>,
) {
    let overlay = shader.is_some();
    let (coords, params) =
        shader.unwrap_or_else(|| ([2, 6, 10, 14].map(|i| coord(data, i) * 100.), &[]));
    let param = |i: usize, default: f32| params.get(i).copied().unwrap_or(default);
    let shape = param(32, data[0] as f32) as u8;
    let repeat = param(33, data[1] as f32) as u8;
    let offset = param(34, 0.) / 100.;
    let strength = (param(35, 100.) / 100.).clamp(0., 1.);
    if strength == 0. {
        return;
    }
    let mut origin = Vector2::ZERO;
    let mut scale = Vector2::ONE;
    let (a, b) = drag
        .filter(|(a, b)| a.distance_squared_to(*b) > 0.01)
        .unwrap_or_else(|| {
            let mut lo = Vector2::ZERO;
            let mut hi = Vector2::new((w - 1) as f32, (pixels.len() / 4 / w - 1) as f32);
            if overlay {
                std::mem::swap(&mut lo, &mut hi);
                for (i, p) in pixels.chunks_exact(4).enumerate() {
                    if p[3] != 0 {
                        let v = Vector2::new((i % w) as f32, (i / w) as f32);
                        lo.x = lo.x.min(v.x);
                        lo.y = lo.y.min(v.y);
                        hi.x = hi.x.max(v.x);
                        hi.y = hi.y.max(v.y);
                    }
                }
            }
            // Godot uses normalized texture coordinates. A freehand drag
            // instead uses pixel coordinates so a radial drag draws a circle.
            origin = lo;
            scale = Vector2::new(1. / (hi.x - lo.x).max(1.), 1. / (hi.y - lo.y).max(1.));
            (
                Vector2::new(coords[0], coords[1]) / 100.,
                Vector2::new(coords[2], coords[3]) / 100.,
            )
        });
    let d = b - a;
    let len = d.length().max(0.0001);
    let square = d.x.abs().max(d.y.abs()).max(0.0001);
    for (i, p) in pixels.chunks_exact_mut(4).enumerate() {
        if (overlay && p[3] == 0) || mask.get(i) == Some(&0) {
            continue;
        }
        let v = (Vector2::new((i % w) as f32, (i / w) as f32) - origin) * scale - a;
        let t = match shape {
            _ if d == Vector2::ZERO => 0.,
            3 if v == Vector2::ZERO => 0.,
            3 => {
                (v.y.atan2(v.x) - d.y.atan2(d.x)).rem_euclid(std::f32::consts::TAU)
                    / std::f32::consts::TAU
            }
            1 => v.length() / len,
            2 => v.x.abs().max(v.y.abs()) / square,
            _ => v.dot(d) / (len * len),
        };
        let t = t - offset;
        let t = match repeat {
            1 => t.rem_euclid(1.),
            2 => 1. - (t.rem_euclid(2.) - 1.).abs(),
            _ => t.clamp(0., 1.),
        };
        let k = RAMP + 4 * (t * STEPS as f32).round() as usize;
        let mut color: [u8; 4] = data[k..k + 4].try_into().unwrap();
        if overlay {
            color[3] = ((color[3] as u16 * p[3] as u16 + 127) / 255) as u8;
        } else {
            color = crate::stroke::blend((&*p).try_into().unwrap(), color, 255, false);
        }
        if strength < 1. {
            for (c, src) in color.iter_mut().zip(p.iter()) {
                *c = (*src as f32 + (*c as f32 - *src as f32) * strength).round() as u8;
            }
        }
        p.copy_from_slice(&color);
    }
}
