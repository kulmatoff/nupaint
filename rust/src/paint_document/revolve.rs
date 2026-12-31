// Orthographic solid of revolution. Each source row supplies a cylinder
// one texel high. Traverse from the near end so the first surface wins.
pub(super) fn render(
    data: &mut [u8],
    w: usize,
    h: usize,
    [side, axis, radius, height]: [f32; 4],
    params: &[f32],
) {
    if w == 0 || h == 0 {
        return;
    }
    let cx = axis.clamp(0., 100.) * w as f32 / 100.;
    let cy = h as f32 / 2.;
    let scale = radius.clamp(1., 400.) / 100.;
    let get = |i, default| params.get(i).copied().unwrap_or(default);
    let tilt = get(46, 18.).clamp(-90., 90.);
    let (sin, cos) = tilt.abs().to_radians().sin_cos();
    let dy = cos.max(0.) * height.clamp(1., 400.) / 100.;
    let (lx, lz) = get(47, -45.).to_radians().sin_cos();
    let shade = get(48, 60.).clamp(0., 100.) / 100.;
    let gloss = get(49, 20.).clamp(0., 100.) / 100.;
    let flip = tilt < 0.;
    let mut profile = Vec::with_capacity(h);
    for row in data.chunks_exact(4 * w) {
        // Measure coverage relative to this profile so translucent paint stays translucent.
        let axis_pixel = (cx - 0.5).ceil() as usize;
        let range = match side.round() as i32 {
            1 => axis_pixel..w,
            2 => 0..((cx + 0.5).floor() as usize).min(w),
            _ => 0..w,
        };
        let row_alpha = row[4 * range.start..4 * range.end]
            .chunks_exact(4)
            .map(|p| p[3])
            .max()
            .unwrap_or(0);
        let mut edge = (0., [0u8; 4]);
        let mut edge_x = 0;
        for x in range.clone() {
            let p = &row[4 * x..4 * x + 4];
            if p[3] == 0 || p[3] < row_alpha.div_ceil(2) {
                continue;
            }
            let dx = x as f32 + 0.5 - cx;
            let r = (dx.abs() + 0.5) * scale;
            if r >= edge.0 {
                edge = (r, p.try_into().unwrap());
                edge_x = x;
            }
        }
        // Keep the contour, but sample inside the antialiased edge without
        // crossing a transparent gap or borrowing from the opposite side.
        if edge.0 > 0. {
            let inward = if edge_x as f32 + 0.5 < cx { 1 } else { -1 };
            for step in 1..=4 {
                let x = edge_x.wrapping_add_signed(inward * step);
                if !range.contains(&x) || (x as f32 + 0.5 - cx) * inward as f32 > 0. {
                    break;
                }
                let p = &row[4 * x..4 * x + 4];
                if p[3] == 0 || edge.1[3] == row_alpha {
                    break;
                }
                if p[3] > edge.1[3] {
                    edge.1 = p.try_into().unwrap();
                }
            }
        }
        profile.push(edge);
    }
    if flip {
        profile.reverse();
    }
    data.fill(0);
    // Convert continuous boundaries to half-open spans of pixel centers.
    let start = |v: f32| (v - 0.5).ceil() as usize;
    let mut previous = 0.;
    for (i, (r, color)) in profile.into_iter().enumerate() {
        let exposed = r > previous;
        previous = r;
        if r == 0. {
            continue;
        }
        let top = cy + (i as f32 - cy) * dy;
        for x in start(cx - r)..start(cx + r).min(w) {
            let nx = (x as f32 + 0.5 - cx) / r;
            let nz = (1. - nx * nx).max(0.).sqrt();
            let rise = r * nz * sin;
            let wall = start(top + rise);
            // A wider ring exposes its end face beyond the preceding row.
            let first = if exposed { start(top - rise) } else { wall };
            let last = start(top + rise + dy).min(h);
            for y in first..last {
                let row = if flip { h - 1 - y } else { y };
                let k = (row * w + x) * 4;
                if data[k + 3] != 0 {
                    continue;
                }
                let (diffuse, highlight) = if y < wall {
                    (0.85, 0.)
                } else {
                    let light = nx * lx + nz * lz;
                    let reflection = 2. * light * nz - lz;
                    (light.max(0.), reflection.max(0.).powi(24))
                };
                for c in 0..3 {
                    let base = color[c] as f32 * (1. - shade * (1. - diffuse));
                    // Tint the reflection with the paint, leaving a small white glint.
                    let specular = (0.8 * base + 0.2 * (255. - base)) * gloss * highlight;
                    data[k + c] = (base + specular).round() as u8;
                }
                data[k + 3] = color[3];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn antialiasing_does_not_fade_the_whole_ring() {
        for alpha in [128, 255] {
            let mut out = [0; 32];
            out[20..24].copy_from_slice(&[200, 30, 10, alpha]);
            out[24..28].copy_from_slice(&[220, 80, 60, 140.min(alpha - 1)]);
            out[28..32].copy_from_slice(&[255, 255, 255, 5]);
            render(&mut out, 8, 1, [1., 50., 100., 100.], &[0.; 50]);
            assert_eq!(out[3], 0);
            for p in out[4..28].chunks_exact(4) {
                assert_eq!(p, [200, 30, 10, alpha]);
            }
        }
    }

    #[test]
    fn side_selection_spins_edge_color_and_preserves_alpha() {
        let mut src = [0; 8 * 4];
        src[4..8].copy_from_slice(&[30, 50, 90, 128]);
        src[20..24].copy_from_slice(&[90, 50, 30, 255]);
        for (side, range, edge) in [(0., 1..7, 4), (1., 2..6, 20), (2., 1..7, 4)] {
            let mut out = src;
            render(&mut out, 8, 1, [side, 50., 100., 100.], &[0.; 50]);
            for (x, p) in out.chunks_exact(4).enumerate() {
                assert_eq!(
                    p,
                    if range.contains(&x) {
                        &src[edge..edge + 4]
                    } else {
                        &[0; 4]
                    }
                );
            }
        }
    }
    #[test]
    fn end_views_show_opposite_caps() {
        let mut params = [0.; 50];
        for (angle, red) in [(90., 10), (-90., 20)] {
            params[46] = angle;
            let mut out = [0; 64];
            out[0..4].copy_from_slice(&[10, 0, 0, 255]);
            out[48..52].copy_from_slice(&[20, 0, 0, 255]);
            render(&mut out, 4, 4, [0., 50., 100., 100.], &params);
            assert_eq!(out[20], red);
            assert_eq!(out[3], 0);
        }
    }
}
