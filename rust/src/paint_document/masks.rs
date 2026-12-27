use super::*;

// Share the RGBA expansion across the brush, picker and selection tools.
// A different mask allocation (including undo) invalidates the cached rows.
pub(super) struct Surface {
    pub source: std::sync::Weak<[u8]>,
    pub rows: Rows,
}
pub(super) fn gray_row(line: &[u8]) -> Arc<[u8]> {
    line.iter().flat_map(|&v| [v, v, v, 255]).collect()
}
pub(super) fn luminance(p: &[u8]) -> u8 {
    ((p[0] as u32 * 54 + p[1] as u32 * 183 + p[2] as u32 * 19) * p[3] as u32 / (256 * 255)) as u8
}

fn coverage(rows: &Rows) -> Arc<[u8]> {
    rows.iter()
        .flat_map(|r| r.chunks_exact(4).map(luminance))
        .collect()
}

impl PaintDocument {
    pub(crate) fn mask_flags(&self, i: usize) -> i32 {
        let l = &self.state.layers[i];
        let o = &l.options;
        if o.mask.is_empty() {
            return 0;
        }
        let can_apply = !l.folder && o.source.is_empty() && o.track.rect.is_none();
        1 | (o.mask_disabled as i32) << 1 | (o.mask_unlinked as i32) << 2 | (can_apply as i32) << 3
    }
    pub(crate) fn mask_region(&self, rect: Rect2i) -> PackedByteArray {
        let mut pixels = PackedByteArray::new();
        let Some((x, y, x1, y1)) = bounds(rect, self.width, self.height) else {
            return pixels;
        };
        let mask = &self.state.layers[self.state.selected].options.mask;
        pixels.resize((x1 - x) * (y1 - y) * 4);
        for (j, row) in pixels
            .as_mut_slice()
            .chunks_exact_mut((x1 - x) * 4)
            .enumerate()
        {
            for (i, p) in row.chunks_exact_mut(4).enumerate() {
                let a = mask
                    .get((j + y) * self.width + x + i)
                    .copied()
                    .unwrap_or(255);
                p.copy_from_slice(&[a, a, a, 255]);
            }
        }
        pixels
    }
    pub(crate) fn mask_thumb(&self, i: usize) -> PackedByteArray {
        let mask = &self.state.layers[i].options.mask;
        let mut out = PackedByteArray::new();
        if !mask.is_empty() {
            out.resize(32 * 32);
            for (k, v) in out.as_mut_slice().iter_mut().enumerate() {
                *v = mask[((k / 32 * 2 + 1) * self.height / 64) * self.width
                    + (k % 32 * 2 + 1) * self.width / 64];
            }
        }
        out
    }
    pub(crate) fn replace_mask_rows(&mut self, rows: &Rows) {
        self.state.layers[self.state.selected].options.mask = coverage(rows);
    }
    pub(crate) fn preview_mask(&self, rows: &Rows, solo: bool) -> PackedByteArray {
        let mask = coverage(rows);
        if solo {
            return PackedByteArray::from(
                mask.iter()
                    .flat_map(|&a| [a, a, a, 255])
                    .collect::<Vec<_>>()
                    .as_slice(),
            );
        }
        let mut layers = self.state.layers.clone();
        layers[self.state.selected].options.mask = mask;
        self.composite_layers(
            Rect2i::from_components(0, 0, self.width as i32, self.height as i32),
            &layers,
        )
    }
    pub(crate) fn clear_mask_pixels(&mut self, sel: &[u8]) {
        self.begin_action();
        let mask = &mut self.state.layers[self.state.selected].options.mask;
        for (i, v) in Arc::make_mut(mask).iter_mut().enumerate() {
            if sel.get(i) != Some(&0) {
                *v = 0;
            }
        }
        self.commit_action();
    }
}

#[godot_api(secondary)]
impl PaintDocument {
    #[func]
    fn layer_mask_flags(&self) -> i32 {
        self.mask_flags(self.state.selected)
    }
    #[func]
    pub(crate) fn mask_pixels(&self) -> PackedByteArray {
        self.state.layers[self.state.selected]
            .options
            .mask
            .as_ref()
            .into()
    }
    #[func]
    pub(crate) fn mask_command(&mut self, action: GString) {
        let i = self.state.selected;
        let flags = self.mask_flags(i);
        if flags == 0 {
            return;
        }
        self.begin_action();
        let layer = &mut self.state.layers[i];
        let o = &mut layer.options;
        match action.to_string().as_str() {
            "disable" => o.mask_disabled = !o.mask_disabled,
            "link" => o.mask_unlinked = !o.mask_unlinked,
            "invert" => {
                for a in Arc::make_mut(&mut o.mask) {
                    *a = 255 - *a;
                }
            }
            "apply" if flags & 8 != 0 => {
                let apply = |rows: &mut Rows| {
                    for (row, mask) in Arc::make_mut(rows)
                        .iter_mut()
                        .zip(o.mask.chunks_exact(self.width))
                    {
                        for (p, &v) in Arc::make_mut(row).chunks_exact_mut(4).zip(mask) {
                            p[3] = ((p[3] as u16 * v as u16 + 127) / 255) as u8;
                        }
                    }
                };
                apply(&mut layer.pixels);
                for rows in o.track.cels.values_mut() {
                    apply(rows);
                }
                o.mask = Arc::default();
                o.mask_disabled = false;
                o.mask_unlinked = false;
            }
            _ => {}
        }
        self.commit_action();
    }
}

// Masks are stored in canvas coordinates. Move a linked mask by the difference
// between the previous and proposed poses, including retained perspective.
impl Layer {
    pub(super) fn follow_mask(&mut self, w: usize, frame: usize, rect: Rect2, key: PoseKey) {
        let o = &mut self.options;
        if o.mask.is_empty() || o.mask_unlinked {
            return;
        }
        let old = o.track.corners(frame);
        let inverse = crate::paint_canvas::transform::inverse_quad(animation::corners(rect, key));
        let h = o.mask.len() / w;
        let mut dest = vec![0; o.mask.len()];
        for (i, a) in dest.iter_mut().enumerate() {
            let uv = inverse(Vector2::new((i % w) as f32 + 0.5, (i / w) as f32 + 0.5));
            let p = rect.position + uv * rect.size;
            let p = old.map_or(p, |(r, c)| animation::project(r, c, p)) - Vector2::splat(0.5);
            if !p.is_finite() || p.x <= -1. || p.y <= -1. || p.x >= w as f32 || p.y >= h as f32 {
                continue;
            }
            let q = p.floor();
            let d = p - q;
            let mut value = 0.;
            for (dy, yw) in [(0, 1. - d.y), (1, d.y)] {
                for (dx, xw) in [(0, 1. - d.x), (1, d.x)] {
                    let x = (q.x as i32 + dx) as usize;
                    let y = (q.y as i32 + dy) as usize;
                    if x < w && y < h {
                        value += o.mask[y * w + x] as f32 * xw * yw;
                    }
                }
            }
            *a = value.round() as u8;
        }
        o.mask = dest.into();
    }
}
