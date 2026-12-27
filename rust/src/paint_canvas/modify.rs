use super::*;

impl PaintCanvas {
    pub(crate) fn modify_selection(&mut self, command: i32, radius: usize) {
        self.finish_interaction();
        if !self.has_selection() {
            return;
        }
        let mask = self.selection.mask.as_slice();
        let width = self.width as usize;
        let result = match command {
            36 => disk(mask, width, radius, true),
            37 => disk(mask, width, radius, false),
            38 => {
                let mut inside = disk(mask, width, radius, false);
                for (p, &original) in inside.iter_mut().zip(mask) {
                    *p = original - *p;
                }
                inside
            }
            39 => smooth(mask, width, radius),
            _ => return,
        };
        self.set_selection(result.into());
    }
}

// Each row's nearest source covers a vertical interval of a circular brush.
// Accumulate interval endpoints so runtime stays linear even at large radii.
fn disk(mask: &[u8], width: usize, r: usize, expand: bool) -> Vec<u8> {
    let height = mask.len() / width;
    let reach: Vec<_> = (0..=r).map(|x| (r * r - x * x).isqrt()).collect();
    let mut distances = vec![0u16; mask.len()];
    for (row, out) in mask
        .chunks_exact(width)
        .zip(distances.chunks_exact_mut(width))
    {
        let mut d = r + 1;
        for (i, &v) in row.iter().enumerate() {
            d = if v == expand as u8 { 0 } else { d + 1 };
            out[i] = d as u16;
        }
        d = r + 1;
        for i in (0..width).rev() {
            d = if row[i] == expand as u8 { 0 } else { d + 1 };
            out[i] = out[i].min(d as u16);
        }
    }
    let mut result = vec![0; mask.len()];
    let mut events = vec![0i32; height + 1];
    for x in 0..width {
        events.fill(0);
        for y in 0..height {
            if let Some(&dy) = reach.get(distances[y * width + x] as usize) {
                events[y.saturating_sub(dy)] += 1;
                events[(y + dy + 1).min(height)] -= 1;
            }
        }
        let mut count = 0;
        for y in 0..height {
            count += events[y];
            let edge = x.min(width - 1 - x).min(y).min(height - 1 - y) < r;
            result[y * width + x] = if expand {
                count > 0
            } else {
                count == 0 && !edge
            } as u8;
        }
    }
    result
}

// Sliding majority filter, counting only neighbors inside the canvas.
fn smooth(mask: &[u8], w: usize, r: usize) -> Vec<u8> {
    let h = mask.len() / w;
    let mut columns = vec![0usize; w];
    let mut out = vec![0; mask.len()];
    for y in 0..h {
        let top = y.saturating_sub(r);
        let end = (y + r + 1).min(h);
        for row in (if y == 0 { 0 } else { (y + r).min(h) })..end {
            for x in 0..w {
                columns[x] += mask[row * w + x] as usize;
            }
        }
        if y > r {
            for x in 0..w {
                columns[x] -= mask[(top - 1) * w + x] as usize;
            }
        }
        let mut count: usize = columns[..r.min(w)].iter().sum();
        for x in 0..w {
            if x + r < w {
                count += columns[x + r];
            }
            if x > r {
                count -= columns[x - r - 1];
            }
            let area = ((x + r + 1).min(w) - x.saturating_sub(r)) * (end - top);
            out[y * w + x] = (count * 2 > area) as u8;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_growth_and_contraction() {
        let mut point = vec![0; 81];
        point[40] = 1;
        let grown = disk(&point, 9, 2, true);
        assert_eq!(grown.iter().sum::<u8>(), 13);
        assert_eq!(disk(&grown, 9, 2, false), point);
        assert_eq!(disk(&[1; 25], 5, 1, false).iter().sum::<u8>(), 9);
        assert_eq!(smooth(&point, 9, 1), vec![0; 81]);
        assert_eq!(smooth(&[1; 6], 3, 8), vec![1; 6]);
    }
}
