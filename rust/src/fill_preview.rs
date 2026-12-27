use palette::{FromColor, Lab, Srgb};
use std::collections::HashMap;
use std::sync::Arc;

pub(crate) type Rows = Arc<Vec<Arc<[u8]>>>;

#[derive(Clone, Copy, Default)]
pub struct FillRegion {
    pub x0: usize,
    pub y0: usize,
    pub x1: usize,
    pub y1: usize,
}

impl FillRegion {
    pub fn is_empty(&self) -> bool {
        self.x0 >= self.x1 || self.y0 >= self.y1
    }

    fn include(&mut self, x: usize, y: usize) {
        if self.is_empty() {
            self.x0 = x;
            self.y0 = y;
            self.x1 = x + 1;
            self.y1 = y + 1;
        } else {
            self.x0 = self.x0.min(x);
            self.y0 = self.y0.min(y);
            self.x1 = self.x1.max(x + 1);
            self.y1 = self.y1.max(y + 1);
        }
    }
}

pub struct FillPreview {
    pub(crate) axis: Option<crate::paint_canvas::guides::Axis>,
    original: Rows,
    mask: Arc<Vec<u8>>,
    rows: Rows,
    width: usize,
    seed_x: usize,
    seed_y: usize,
    target: [u8; 4],
    replacement: [u8; 4],
    uniform: bool,
    tolerance: Option<f32>,
    unchanged: std::ops::Range<f32>,
    bounds: FillRegion,
    #[cfg(test)]
    active_count: usize,
}

#[inline]
pub(crate) fn to_lab(pixel: &[u8]) -> Lab {
    Lab::from_color(Srgb::new(
        pixel[0] as f32 / 255.0,
        pixel[1] as f32 / 255.0,
        pixel[2] as f32 / 255.0,
    ))
}

#[inline]
pub(crate) fn difference(pixel: &[u8], target: &[u8], target_lab: &Lab) -> f32 {
    if pixel == target {
        return 0.0;
    }

    if pixel[3] == 0 && target[3] == 0 {
        return 0.0;
    }

    let lab = to_lab(pixel);

    let dl = lab.l - target_lab.l;
    let da = lab.a - target_lab.a;
    let db = lab.b - target_lab.b;

    let alpha = (pixel[3] as f32 - target[3] as f32) * (100.0 / 255.0);

    (dl * dl + da * da + db * db + alpha * alpha).sqrt()
}

impl FillPreview {
    pub fn new(original: Rows, seed_x: usize, seed_y: usize, replacement: [u8; 4]) -> Option<Self> {
        let first = original.first()?;
        let width = first.len() / 4;
        if seed_x >= width
            || seed_y >= original.len()
            || original.iter().any(|row| row.len() != width * 4)
        {
            return None;
        }
        let target: [u8; 4] = original[seed_y][seed_x * 4..seed_x * 4 + 4]
            .try_into()
            .ok()?;
        // New layers and solid fills share one row. Compare it only once.
        let uniform = first.chunks_exact(4).all(|p| p == target)
            && original
                .iter()
                .all(|row| Arc::ptr_eq(row, first) || row == first);
        Some(Self {
            axis: None,
            rows: original.clone(),
            mask: Arc::default(),
            original,
            width,
            seed_x,
            seed_y,
            target,
            replacement,
            uniform,
            tolerance: None,
            unchanged: 0.0..0.0,
            bounds: FillRegion::default(),
            #[cfg(test)]
            active_count: 0,
        })
    }

    pub fn restrict(&mut self, mask: Arc<Vec<u8>>) {
        if !mask.is_empty() {
            self.uniform = false;
        }
        self.mask = mask;
    }

    pub fn rows(&self) -> &Rows {
        &self.rows
    }
    pub fn set_reference(&mut self, target: [u8; 4]) -> bool {
        if self.target == target {
            return false;
        }
        self.target = target;
        self.tolerance = None;
        self.unchanged = 0.0..0.0;
        true
    }

    pub fn set_tolerance(&mut self, tolerance: f32) -> FillRegion {
        if !tolerance.is_finite() {
            return FillRegion::default();
        }
        let tolerance = tolerance.max(0.0);
        let previous = self.tolerance.replace(tolerance);
        if previous == Some(tolerance) || self.unchanged.contains(&tolerance) {
            return FillRegion::default();
        }
        let height = self.original.len();
        if self.uniform {
            let original = &self.original[0][..4];
            let matches = difference(original, &self.target, &to_lab(&self.target)) <= tolerance;
            #[cfg(test)]
            {
                self.active_count = if matches { self.width * height } else { 0 };
            }
            let paint = matches && original != self.replacement;
            if paint != Arc::ptr_eq(&self.rows, &self.original) {
                return FillRegion::default();
            }
            self.rows = if paint {
                let row: Arc<[u8]> = self.replacement.repeat(self.width).into();
                Arc::new(vec![row; height])
            } else {
                self.original.clone()
            };
            return FillRegion {
                x0: 0,
                y0: 0,
                x1: self.width,
                y1: height,
            };
        }

        // Recompute from the immutable source so reducing tolerance restores pixels.
        let width = self.width;
        let mut rows = self.original.as_ref().clone();
        let mut visited = vec![0u64; (width * height).div_ceil(64)];

        let mut bounds = FillRegion::default();
        let lab = to_lab(&self.target);
        let mut cache = HashMap::new();
        // Between the largest accepted difference and the smallest rejected
        // boundary difference the connected region cannot change.
        self.unchanged = 0.0..f32::INFINITY;
        #[cfg(test)]
        {
            self.active_count = 0;
        }
        // Mark tested pixels, including rejected edges. A queued run is expanded
        // immediately so adjacent runs never enqueue the same pixels twice.
        let mut accept = |x: usize, y: usize| {
            let index = y * width + x;
            if !self.mask.is_empty() && self.mask[index] == 0 {
                return false;
            }
            let bit = 1u64 << (index % 64);
            let word = &mut visited[index / 64];
            if *word & bit != 0 {
                return false;
            }
            *word |= bit;
            let p: [u8; 4] = self.original[y][4 * x..4 * x + 4].try_into().unwrap();
            if p == self.target || (p[3] == 0 && self.target[3] == 0) {
                return true;
            }
            if let Some(&result) = cache.get(&p) {
                return result;
            }
            let delta = difference(&p, &self.target, &lab);
            let result = delta <= tolerance;
            if result {
                self.unchanged.start = self.unchanged.start.max(delta);
            } else {
                self.unchanged.end = self.unchanged.end.min(delta);
            }
            if cache.len() < 65536 {
                cache.insert(p, result);
            }
            result
        };
        let mut expand = |x: usize, y: usize| {
            if !accept(x, y) {
                return None;
            }
            let mut left = x;
            let mut right = x + 1;
            while left > 0 && accept(left - 1, y) {
                left -= 1;
            }
            while right < width && accept(right, y) {
                right += 1;
            }
            Some((left as u32, right as u32, y as u32))
        };
        let mut stack = Vec::new();
        stack.extend(expand(self.seed_x, self.seed_y));
        let mut filled = self.axis.map(|_| vec![0u8; width * height]);
        while let Some((left, right, y)) = stack.pop() {
            let (left, right, y) = (left as usize, right as usize, y as usize);
            #[cfg(test)]
            {
                self.active_count += right - left;
            }
            if let Some(mask) = &mut filled {
                mask[y * width + left..y * width + right].fill(1);
            }
            let range = left * 4..right * 4;
            if self.original[y][range.clone()]
                .chunks_exact(4)
                .any(|p| p != self.replacement)
            {
                let dst = &mut Arc::make_mut(&mut rows[y])[range];
                for pixel in dst.chunks_exact_mut(4) {
                    pixel.copy_from_slice(&self.replacement);
                }
                bounds.include(left, y);
                bounds.include(right - 1, y);
            }
            for ny in [y.wrapping_sub(1), y + 1] {
                if ny >= height {
                    continue;
                }
                let mut col = left;
                while col < right {
                    if let Some(run) = expand(col, ny) {
                        col = run.1 as usize;
                        stack.push(run);
                    } else {
                        col += 1;
                    }
                }
            }
        }
        // Reflect the connected footprint, even if the opposite seed has a
        // different color or lies outside the drawing.
        if let (Some(axis), Some(mut mask)) = (self.axis, filled) {
            axis.mirror_mask(&mut mask, width);
            for (index, covered) in mask.into_iter().enumerate() {
                if covered == 0 || (!self.mask.is_empty() && self.mask[index] == 0) {
                    continue;
                }
                let (x, y) = (index % width, index / width);
                if rows[y][x * 4..x * 4 + 4] != self.replacement {
                    Arc::make_mut(&mut rows[y])[x * 4..x * 4 + 4]
                        .copy_from_slice(&self.replacement);
                    bounds.include(x, y);
                }
            }
        }
        self.rows = Arc::new(rows);
        let mut dirty = std::mem::replace(&mut self.bounds, bounds);
        if !bounds.is_empty() {
            dirty.include(bounds.x0, bounds.y0);
            dirty.include(bounds.x1 - 1, bounds.y1 - 1);
        }
        dirty
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reflected_fill_uses_the_original_footprint() {
        let row: Arc<[u8]> = Arc::from([1, 0, 0, 255, 2, 0, 0, 255, 3, 0, 0, 255, 3, 0, 0, 255]);
        let mut f = FillPreview::new(Arc::new(vec![row]), 0, 0, [9, 0, 0, 255]).unwrap();
        f.axis = Some(crate::paint_canvas::guides::Axis {
            center: godot::prelude::Vector2::new(2., 0.),
            angle: 0.,
        });
        f.set_tolerance(0.);
        assert_eq!(
            f.rows()[0]
                .chunks_exact(4)
                .map(|p| p[0])
                .collect::<Vec<_>>(),
            [9, 2, 3, 9]
        );
    }

    #[test]
    fn solid_fill_shares_rows_and_preserves_source() {
        let original = Arc::new(vec![Arc::from(vec![0u8; 4096 * 4]); 7000]);
        let mut preview = FillPreview::new(original.clone(), 4095, 6999, [255, 0, 0, 255]).unwrap();
        let dirty = preview.set_tolerance(0.0);
        assert_eq!((dirty.x1, dirty.y1), (4096, 7000));
        assert!(Arc::ptr_eq(&preview.rows()[0], &preview.rows()[6999]));
        assert_eq!(original[0][0], 0);
        assert!(preview.set_tolerance(300.0).is_empty());
    }

    #[test]
    fn tolerance_reaches_around_barriers_but_not_across_diagonals() {
        let a = [0, 0, 0, 255];
        let b = [255, 255, 255, 255];
        let rows: Rows = Arc::new(vec![
            [a, b, a, b].concat().into(),
            [a, a, a, b].concat().into(),
            [b, b, b, a].concat().into(),
        ]);
        let mut preview = FillPreview::new(rows, 0, 0, [255, 0, 0, 255]).unwrap();
        preview.set_tolerance(0.0);
        assert_eq!(preview.active_count, 5);
        assert!(preview.set_tolerance(20.0).is_empty());
        preview.set_tolerance(300.0);
        assert_eq!(preview.active_count, 12);
        preview.set_tolerance(0.0);
        assert_eq!(preview.active_count, 5);
    }

    #[test]
    fn decreasing_tolerance_restores_pixels() {
        let original = vec![0, 0, 0, 255, 128, 128, 128, 255, 255, 255, 255, 255];

        let mut preview = FillPreview::new(
            Arc::new(vec![original.clone().into()]),
            0,
            0,
            [255, 0, 0, 255],
        )
        .unwrap();

        preview.set_tolerance(200.0);

        assert_eq!(preview.active_count, 3);

        preview.set_tolerance(0.0);

        assert_eq!(preview.active_count, 1);

        assert_eq!(&preview.rows()[0][4..], &original[4..]);
    }

    #[test]
    fn fill_does_not_cross_barrier() {
        let original = vec![0, 0, 0, 255, 255, 255, 255, 255, 0, 0, 0, 255];

        let mut preview =
            FillPreview::new(Arc::new(vec![original.into()]), 0, 0, [255, 0, 0, 255]).unwrap();

        preview.set_tolerance(10.0);

        assert_eq!(preview.active_count, 1);
    }

    #[test]
    fn repeated_tolerance_is_noop() {
        let original = vec![0, 0, 0, 255];

        let mut preview =
            FillPreview::new(Arc::new(vec![original.into()]), 0, 0, [255, 0, 0, 255]).unwrap();

        preview.set_tolerance(10.0);

        assert!(preview.set_tolerance(10.0).is_empty());
    }
}
