use crate::fill_preview::{Rows, difference, to_lab};
use godot::prelude::*;
pub(super) fn polygon(mask: &mut [u8], width: usize, points: &[Vector2]) {
    let mut crossings = Vec::new();
    for (y, row) in mask.chunks_exact_mut(width).enumerate() {
        let y = y as f32 + 0.5;
        crossings.clear();
        for (&a, &b) in points.iter().zip(points.iter().cycle().skip(1)) {
            if (a.y > y) != (b.y > y) {
                crossings.push(a.x + (b.x - a.x) * (y - a.y) / (b.y - a.y));
            }
        }
        crossings.sort_unstable_by(f32::total_cmp);
        for pair in crossings.chunks_exact(2) {
            let edge = |x: f32| ((x - 0.5).ceil() as usize).min(width);
            row[edge(pair[0])..edge(pair[1])].fill(1);
        }
    }
}

// Add one connected color region to the mask. Quick Selection samples
// successive seeds along the gesture, skipping regions already included.
pub(super) fn by_color(
    rows: &Rows,
    width: usize,
    seed: usize,
    tolerance: f32,
    connected: bool,
    mask: &mut [u8],
) {
    if mask[seed] != 0 {
        return;
    }
    let target = &rows[seed / width][seed % width * 4..seed % width * 4 + 4];
    let lab = to_lab(target);
    let matches = |i: usize| {
        let x = i % width * 4;
        difference(&rows[i / width][x..x + 4], target, &lab) <= tolerance
    };
    if !connected {
        for (i, v) in mask.iter_mut().enumerate() {
            *v = matches(i) as u8;
        }
        return;
    }
    let mut queue = std::collections::VecDeque::from([seed]);
    mask[seed] = 1;
    while let Some(i) = queue.pop_front() {
        let mut check = |n: usize| {
            if mask[n] == 0 && matches(n) {
                mask[n] = 1;
                queue.push_back(n)
            }
        };
        if i % width > 0 {
            check(i - 1)
        }
        if i % width + 1 < width {
            check(i + 1)
        }
        if i >= width {
            check(i - width)
        }
        if i + width < rows.len() * width {
            check(i + width)
        }
    }
}

// Search for the closest strong color or alpha edge on the active layer.
pub(super) fn snap(rows: &Rows, p: Vector2, radius: i32) -> Vector2 {
    let w = rows[0].len() as i32 / 4;
    let h = rows.len() as i32;
    let mut best = 0.05;
    let mut result = p;
    for y in (p.y as i32 - radius).max(0)..=(p.y as i32 + radius).min(h - 1) {
        for x in (p.x as i32 - radius).max(0)..=(p.x as i32 + radius).min(w - 1) {
            let pixel = |x: i32, y: i32| &rows[y as usize][x as usize * 4..x as usize * 4 + 4];
            let a = pixel(x, y);
            for (dx, dy) in [(1, 0), (0, 1)] {
                if x + dx >= w || y + dy >= h {
                    continue;
                }
                let b = pixel(x + dx, y + dy);
                if a == b {
                    continue;
                }
                let edge = Vector2::new(
                    x as f32 + 0.5 + dx as f32 * 0.5,
                    y as f32 + 0.5 + dy as f32 * 0.5,
                );
                let mut contrast = a[3].abs_diff(b[3]) as f32 / 255.;
                for c in 0..3 {
                    contrast = contrast.max(
                        (a[c] as f32 * a[3] as f32 - b[c] as f32 * b[3] as f32).abs() / 65025.,
                    );
                }
                let score = contrast * (1. - edge.distance_to(p) / radius as f32);
                if score > best {
                    best = score;
                    result = edge;
                }
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn wand_stops_at_barrier_and_similar_colors_crosses_it() {
        let rows: Rows = Arc::new(vec![
            Arc::from([
                255, 0, 0, 255, 0, 0, 0, 255, 255, 0, 0, 255
            ]);
            3
        ]);
        let mut mask = vec![0; 9];
        by_color(&rows, 3, 0, 0., true, &mut mask);
        assert_eq!(mask, [1, 0, 0, 1, 0, 0, 1, 0, 0]);
        mask.fill(0);
        by_color(&rows, 3, 0, 0., false, &mut mask);
        assert_eq!(mask, [1, 0, 1, 1, 0, 1, 1, 0, 1]);
        assert_eq!(
            snap(&rows, Vector2::new(0.75, 1.5), 4),
            Vector2::new(1., 1.5)
        );
    }

    #[test]
    fn lasso_clips_to_canvas_and_closes_last_edge() {
        let mut mask = vec![0; 16];
        polygon(
            &mut mask,
            4,
            &[
                Vector2::new(-2., -1.),
                Vector2::new(3., -1.),
                Vector2::new(3., 2.),
                Vector2::new(-2., 2.),
            ],
        );
        assert_eq!(mask, [1, 1, 1, 0, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    }
}

pub(super) fn combine(mask: &mut [u8], original: &[u8], mode: u8) {
    if mode == 0 || original.is_empty() {
        return;
    }
    for (v, old) in mask.iter_mut().zip(original) {
        *v = match mode {
            1 => *old | *v,
            2 => *old & (1 - *v),
            _ => *old & *v,
        };
    }
}
