// Sample a repeating cell in pattern space. Work per output pixel so very small
// cells, large offsets and mostly transparent layers do not spawn extra copies.
pub(super) fn render(
    dst: &mut [u8],
    w: usize,
    h: usize,
    [pattern, scale, gap_x, gap_y]: [f32; 4],
    params: &[f32],
) {
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for (y, row) in dst.chunks_exact(w * 4).enumerate() {
        let mut filled = row.chunks_exact(4).enumerate().filter(|(_, p)| p[3] != 0);
        if let Some((x, _)) = filled.next() {
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(filled.next_back().map_or(x, |(i, _)| i) + 1);
            y1 = y + 1;
        }
    }
    if x1 == 0 {
        return;
    }
    let mode = pattern as usize;
    let get = |i: usize, d: f32| params.get(40 + i).copied().unwrap_or(d);
    let scale = scale.clamp(1., 1000.) / 100.;
    let (sw, sh) = (x1 - x0, y1 - y0);
    let (tw, th) = ((sw as f32 * scale).max(1.), (sh as f32 * scale).max(1.));
    let (cw, ch) = if mode == 8 {
        (tw.max(th), tw.max(th))
    } else {
        (tw, th)
    };
    let (px, py) = (cw + gap_x.max(0.), ch + gap_y.max(0.));
    let (cx, cy) = (
        x0 as f32 + cw * 0.5 + get(0, 0.),
        y0 as f32 + ch * 0.5 + get(1, 0.),
    );
    let (sin, cos) = get(2, 0.).to_radians().sin_cos();
    let stagger = get(3, 50.) / 100.;
    let src = Motif::new(dst, w, x0, y0, sw, sh, (1. / scale).floor() as usize);
    let (sx, sy) = (src.w as f32 / tw, src.h as f32 / th);
    super::filters::bands(dst, w, h, |start, chunk| {
        for (y, row) in chunk.chunks_exact_mut(w * 4).enumerate() {
            let dy = (start + y) as f32 + 0.5 - cy;
            for (x, p) in row.chunks_exact_mut(4).enumerate() {
                let dx = x as f32 + 0.5 - cx;
                let mut u = dx * cos + dy * sin;
                let mut v = dy * cos - dx * sin;
                if mode == 1 && ((v / py + 0.5).floor() as i32) & 1 != 0 {
                    u -= px * stagger;
                }
                if mode == 2 && ((u / px + 0.5).floor() as i32) & 1 != 0 {
                    v -= py * stagger;
                }
                let col = (u / px + 0.5).floor();
                let line = (v / py + 0.5).floor();
                u -= col * px;
                v -= line * py;
                let (i, j) = (col as i32, line as i32);
                match mode {
                    3..=5 => {
                        if mode != 4 && i & 1 != 0 {
                            u = -u;
                        }
                        if mode != 3 && j & 1 != 0 {
                            v = -v;
                        }
                    }
                    6 if (i + j) & 1 != 0 => {
                        u = -u;
                        v = -v;
                    }
                    7 if (i + j) & 1 != 0 => {
                        p.fill(0);
                        continue;
                    }
                    8 => {
                        (u, v) = match (i + j).rem_euclid(4) {
                            1 => (v, -u),
                            2 => (-u, -v),
                            3 => (-v, u),
                            _ => (u, v),
                        }
                    }
                    _ => {}
                }
                u += tw * 0.5;
                v += th * 0.5;
                if (cw > tw || gap_x > 0.) && (u < 0. || u >= tw)
                    || (ch > th || gap_y > 0.) && (v < 0. || v >= th)
                {
                    p.fill(0);
                } else {
                    p.copy_from_slice(&src.sample(u * sx - 0.5, v * sy - 0.5));
                }
            }
        }
    });
}

struct Motif {
    w: usize,
    h: usize,
    pixels: Vec<[u8; 4]>,
}
impl Motif {
    // Box-filter before minification, weighting RGB by alpha to avoid dark
    // halos and retaining the same sampling footprint across every copy.
    fn new(
        src: &[u8],
        stride: usize,
        left: usize,
        top: usize,
        width: usize,
        height: usize,
        step: usize,
    ) -> Self {
        let step = step.max(1);
        let w = width.div_ceil(step);
        let h = height.div_ceil(step);
        let mut pixels = Vec::with_capacity(w * h);
        if step == 1 {
            for y in top..top + h {
                let first = (y * stride + left) * 4;
                pixels.extend(
                    src[first..first + w * 4]
                        .chunks_exact(4)
                        .map(|p| [p[0], p[1], p[2], p[3]]),
                );
            }
            return Self { w, h, pixels };
        }
        for y in 0..h {
            for x in 0..w {
                let mut total = [0u32; 4];
                let mut n = 0;
                for j in top + y * height / h..top + (y + 1) * height / h {
                    let start = j * stride + left;
                    for i in start + x * width / w..start + (x + 1) * width / w {
                        let a = src[i * 4 + 3] as u32;
                        for k in 0..3 {
                            total[k] += src[i * 4 + k] as u32 * a;
                        }
                        total[3] += a;
                        n += 1;
                    }
                }
                let a = total[3];
                let mut p = [0; 4];
                if a > 0 {
                    for k in 0..3 {
                        p[k] = ((total[k] + a / 2) / a) as u8;
                    }
                    p[3] = ((a + n / 2) / n) as u8;
                }
                pixels.push(p);
            }
        }
        Self { w, h, pixels }
    }
    #[inline]
    fn sample(&self, x: f32, y: f32) -> [u8; 4] {
        let x = x.clamp(0., (self.w - 1) as f32);
        let y = y.clamp(0., (self.h - 1) as f32);
        let (i, j) = (x as usize, y as usize);
        let (a, b) = (x - i as f32, y - j as f32);
        let index = j * self.w + i;
        if a == 0. && b == 0. {
            return self.pixels[index];
        }
        let right = usize::from(i + 1 < self.w);
        let down = usize::from(j + 1 < self.h) * self.w;
        let mut rgb = [0.; 3];
        let mut alpha = 0.;
        for (offset, weight) in [
            (0, (1. - a) * (1. - b)),
            (right, a * (1. - b)),
            (down, b * (1. - a)),
            (right + down, a * b),
        ] {
            let p = self.pixels[index + offset];
            let opacity = weight * p[3] as f32;
            alpha += opacity;
            for k in 0..3 {
                rgb[k] += p[k] as f32 * opacity;
            }
        }
        if alpha < 0.5 {
            return [0; 4];
        }
        let [r, g, b] = rgb.map(|v| (v / alpha).round() as u8);
        [r, g, b, alpha.round() as u8]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const RED: [u8; 4] = [255, 0, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 255, 127];
    const EMPTY: [u8; 4] = [0; 4];

    #[test]
    fn grid_uses_artwork_bounds_and_preserves_alpha() {
        let mut data = [EMPTY, RED, BLUE, EMPTY, EMPTY, EMPTY].concat();
        render(&mut data, 6, 1, [0., 100., 0., 0.], &[]);
        assert_eq!(data, [BLUE, RED, BLUE, RED, BLUE, RED].concat());
    }
    #[test]
    fn mirror_and_gap_are_symmetric_at_negative_indices() {
        let mut data = [EMPTY, EMPTY, EMPTY, RED, BLUE, EMPTY, EMPTY, EMPTY].concat();
        render(&mut data, 8, 1, [3., 100., 1., 0.], &[]);
        assert_eq!(
            data,
            [BLUE, RED, EMPTY, RED, BLUE, EMPTY, BLUE, RED].concat()
        );
    }
    #[test]
    fn shrinking_does_not_leak_rgb_from_empty_pixels() {
        let mut data = [RED, [0, 255, 0, 0], RED, RED].concat();
        render(&mut data, 4, 1, [0., 50., 0., 0.], &[]);
        assert_eq!(
            data,
            [[255, 0, 0, 128], RED, [255, 0, 0, 128], RED].concat()
        );
    }
}
