// Adaptive palettes shared by the two reduction effects and GIF encoding.
use std::collections::HashMap;
pub(super) type Rgb = [u8; 3];

fn dist(a: Rgb, b: Rgb, weighted: bool) -> i32 {
    let [r, g, b] = std::array::from_fn(|i| {
        let d = a[i] as i32 - b[i] as i32;
        d * d
    });
    if weighted {
        2 * r + 4 * g + b
    } else {
        r + g + b
    }
}
pub(super) fn nearest(c: Rgb, palette: &[Rgb], weighted: bool) -> usize {
    palette
        .iter()
        .enumerate()
        .min_by_key(|(_, p)| dist(c, **p, weighted))
        .map_or(0, |(i, _)| i)
}
fn centroid(group: &[(Rgb, u32)]) -> Rgb {
    let n = group.iter().map(|p| p.1 as u64).sum::<u64>().max(1);
    std::array::from_fn(|i| {
        ((group
            .iter()
            .map(|p| p.0[i] as u64 * p.1 as u64)
            .sum::<u64>()
            + n / 2)
            / n) as u8
    })
}
pub(super) fn palette(data: &[u8], limit: usize, method: i32) -> Vec<Rgb> {
    let mut exact = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for p in data.chunks_exact(4).filter(|p| p[3] > 0) {
        let rgb = [p[0], p[1], p[2]];
        if seen.insert(rgb) {
            exact.push(rgb);
            if exact.len() > limit {
                break;
            }
        }
    }
    if exact.len() <= limit {
        return exact;
    }
    let mut histogram = vec![([0u64; 3], 0u32); 32768];
    for p in data.chunks_exact(4).filter(|p| p[3] > 0) {
        let slot =
            ((p[0] as usize >> 3) << 10) | ((p[1] as usize >> 3) << 5) | (p[2] as usize >> 3);
        let (sum, n) = &mut histogram[slot];
        *n += 1;
        for i in 0..3 {
            sum[i] += p[i] as u64;
        }
    }
    let mut colors: Vec<_> = histogram
        .into_iter()
        .filter(|p| p.1 > 0)
        .map(|(s, n)| (s.map(|v| (v / n as u64) as u8), n))
        .collect();
    if method == 2 {
        colors.sort_by_key(|p| std::cmp::Reverse(p.1));
        return colors.iter().take(limit).map(|p| p.0).collect();
    }
    let mut groups = vec![colors];
    while groups.len() < limit {
        let Some((_, index, channel)) = groups
            .iter()
            .enumerate()
            .filter(|(_, g)| g.len() > 1)
            .map(|(idx, g)| {
                let mut lo = [255u8; 3];
                let mut hi = [0u8; 3];
                let mut n = 0u64;
                for (c, f) in g {
                    n += *f as u64;
                    for k in 0..3 {
                        lo[k] = lo[k].min(c[k]);
                        hi[k] = hi[k].max(c[k]);
                    }
                }
                let k = (0..3).max_by_key(|&k| hi[k] - lo[k]).unwrap();
                ((hi[k] - lo[k]) as u64 * (n as f64).sqrt() as u64, idx, k)
            })
            .max()
        else {
            break;
        };
        let g = &mut groups[index];
        g.sort_unstable_by_key(|p| p.0[channel]);
        let half = g.iter().map(|p| p.1).sum::<u32>().div_ceil(2);
        let mut n = 0;
        let split = (g
            .iter()
            .position(|p| {
                n += p.1;
                n >= half
            })
            .unwrap()
            + 1)
        .min(g.len() - 1);
        let tail = g.split_off(split);
        groups.push(tail);
    }
    let mut out: Vec<_> = groups.iter().map(|g| centroid(g)).collect();
    if method == 1 {
        for _ in 0..5 {
            let mut assigned = vec![vec![]; out.len()];
            for p in groups.iter().flatten() {
                assigned[nearest(p.0, &out, true)].push(*p);
            }
            for (p, g) in out.iter_mut().zip(assigned) {
                if !g.is_empty() {
                    *p = centroid(&g);
                }
            }
        }
    }
    out
}
pub(super) fn map(data: &mut [u8], width: usize, colors: &[Rgb], method: i32) {
    if colors.is_empty() {
        return;
    }
    let mut cache = HashMap::new();
    for (i, p) in data.chunks_exact_mut(4).enumerate() {
        if p[3] == 0 {
            continue;
        }
        let d = if method == 2 {
            [[-16, 8], [16, -8]][i / width % 2][i % 2]
        } else {
            0
        };
        let color = std::array::from_fn(|k| p[k].saturating_add_signed(d));
        if cache.len() > 65536 {
            cache.clear();
        }
        let picked = cache
            .entry(color)
            .or_insert_with(|| colors[nearest(color, colors, method != 0)]);
        p[..3].copy_from_slice(picked);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_ignores_hidden_rgb_and_preserves_alpha() {
        let mut data = [
            11, 22, 33, 0, 22, 33, 44, 127, 22, 33, 44, 200, 33, 44, 55, 255,
        ];
        assert_eq!(palette(&data, 64, 0), vec![[22, 33, 44], [33, 44, 55]]);
        map(&mut data, 2, &[[12, 34, 56]], 0);
        assert_eq!(
            data,
            [
                11, 22, 33, 0, 12, 34, 56, 127, 12, 34, 56, 200, 12, 34, 56, 255
            ]
        );
    }

    #[test]
    fn reduction_algorithms_obey_color_limit() {
        let input: Vec<_> = (0u8..=255)
            .flat_map(|i| [i, i.wrapping_mul(4), 255 - i, 255])
            .collect();
        for method in 0..3 {
            let pal = palette(&input, 8, method);
            assert_eq!(pal.len(), 8);
            for mapping in 0..3 {
                let mut data = input.clone();
                map(&mut data, 16, &pal, mapping);
                assert!(
                    data.chunks_exact(4)
                        .all(|p| pal.iter().any(|rgb| p[..3] == *rgb))
                );
            }
        }
    }
}
