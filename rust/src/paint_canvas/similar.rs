use crate::fill_preview::{Rows, difference, to_lab};
use std::sync::Arc;

// Each threshold is the first 0.1 tolerance step at which this pixel matches.
// Keep repeated rows shared so large solid canvases remain cheap.
pub(super) struct Similar {
    pub axis: Option<super::guides::Axis>,
    rows: Rows,
    pub original: Arc<Vec<u8>>,
    mode: u8,
    thresholds: Vec<Arc<[u16]>>,
    target: Option<[u8; 4]>,
    unchanged: std::ops::Range<u16>,
}
impl Similar {
    pub fn new(rows: Rows, original: Arc<Vec<u8>>, mode: u8) -> Self {
        Self {
            axis: None,
            rows,
            original,
            mode,
            thresholds: vec![],
            target: None,
            unchanged: 0..0,
        }
    }

    fn measure(&mut self, target: [u8; 4]) {
        let lab = to_lab(&target);
        self.thresholds.clear();
        let mut cache = vec![None; 8192];
        for (y, row) in self.rows.iter().enumerate() {
            if y > 0 && Arc::ptr_eq(row, &self.rows[y - 1]) {
                self.thresholds.push(self.thresholds[y - 1].clone());
                continue;
            }
            let values: Vec<u16> = row
                .chunks_exact(4)
                .map(|p| {
                    let key = u32::from_le_bytes(p.try_into().unwrap());
                    let slot = &mut cache[(key.wrapping_mul(2654435761) >> 19) as usize];
                    if let Some((old, d)) = *slot {
                        if old == key {
                            return d;
                        }
                    }
                    let d = (difference(p, &target, &lab) * 10.).ceil() as u16;
                    *slot = Some((key, d));
                    d
                })
                .collect();
            self.thresholds.push(values.into());
        }
        self.target = Some(target);
        self.unchanged = 0..0;
    }

    pub fn update(&mut self, target: [u8; 4], tolerance: f32) -> Option<Arc<Vec<u8>>> {
        if self.target != Some(target) {
            self.measure(target);
        }
        let step = (tolerance * 10.).round() as u16;
        if self.unchanged.contains(&step) {
            return None;
        }
        let mut lo = 0;
        let mut hi = u16::MAX;
        let width = self.rows[0].len() / 4;
        let mut mask = Vec::with_capacity(width * self.rows.len());
        for (y, values) in self.thresholds.iter().enumerate() {
            if y > 0 && Arc::ptr_eq(values, &self.thresholds[y - 1]) {
                mask.extend_from_within((y - 1) * width..y * width);
                continue;
            }
            for &d in values.iter() {
                if d <= step {
                    lo = lo.max(d);
                } else {
                    hi = hi.min(d);
                }
                mask.push((d <= step) as u8);
            }
        }
        self.unchanged = lo..hi;
        if let Some(a) = self.axis {
            a.mirror_mask(&mut mask, width);
        }
        super::mask::combine(&mut mask, &self.original, self.mode);
        Some(Arc::new(mask))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn live_matching_uses_the_original_mask_and_changed_reference() {
        let a = [0, 0, 0, 255];
        let b = [255, 255, 255, 255];
        let rows: Rows = Arc::new(vec![Arc::from([a, b, a].concat())]);
        let mut preview = Similar::new(rows, Arc::new(vec![1, 0, 0]), 1);
        assert_eq!(*preview.update(a, 0.).unwrap(), [1, 0, 1]);
        assert_eq!(*preview.update(a, 300.).unwrap(), [1, 1, 1]);
        assert_eq!(*preview.update(a, 0.).unwrap(), [1, 0, 1]);
        assert_eq!(*preview.update(b, 0.).unwrap(), [1, 1, 0]);
    }
}
