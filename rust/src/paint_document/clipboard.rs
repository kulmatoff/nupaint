use super::*;

pub(crate) struct LayerClip {
    layers: Vec<Layer>,
    width: usize,
    height: usize,
    area: (usize, usize, usize, usize),
}
impl PaintDocument {
    pub(super) fn pixel_targets(&self) -> Vec<usize> {
        (0..self.state.layers.len())
            .filter(|&i| !self.folder(i) && self.targeted(i))
            .collect()
    }
    pub(crate) fn capture_layers(&self, mask: &[u8]) -> Option<LayerClip> {
        let mut layers = Vec::new();
        let mut area = (0, 0, self.width, self.height);
        if !mask.is_empty() {
            if mask.len() != self.width * self.height {
                return None;
            }
            area = (self.width, self.height, 0, 0);
            for (y, line) in mask.chunks_exact(self.width).enumerate() {
                if let Some(x) = line.iter().position(|&v| v != 0) {
                    area.0 = area.0.min(x);
                    area.1 = area.1.min(y);
                    area.2 = area.2.max(line.iter().rposition(|&v| v != 0).unwrap() + 1);
                    area.3 = y + 1;
                }
            }
            if area.2 == 0 {
                return None;
            }
        }
        for i in self.roots() {
            for j in self.first(i)..=i {
                let mut l = self.state.layers[j].clone();
                l.depth -= self.depth(i);
                l.extra = false;
                if !mask.is_empty() && !l.folder {
                    l.pixels = self.masked_copy(j, mask).pixels;
                }
                layers.push(l);
            }
        }
        Some(LayerClip {
            layers,
            width: self.width,
            height: self.height,
            area,
        })
    }
    pub(crate) fn clip_image(&self, clip: &LayerClip) -> Option<Gd<godot::classes::Image>> {
        let (x, y, x1, y1) = clip.area;
        let size = Vector2i::new((x1 - x) as i32, (y1 - y) as i32);
        let rect = Rect2i::new(Vector2i::new(x as i32, y as i32), size);
        let pixels = self.composite_layers(rect, &clip.layers);
        godot::classes::Image::create_from_data(
            size.x,
            size.y,
            false,
            godot::classes::image::Format::RGBA8,
            &pixels,
        )
    }
    pub(crate) fn paste_layers(&mut self, clip: &LayerClip) {
        self.begin_action();
        let (index, depth) = if clip.layers.iter().any(|l| l.folder) {
            (self.state.selected + 1, self.depth(self.state.selected))
        } else {
            self.insertion()
        };
        if clip.max_depth() + depth > folders::MAX_DEPTH {
            self.cancel_action();
            return;
        }
        let mut copies = Vec::new();
        for l in &clip.layers {
            let mut copy = l.clone();
            if (self.width, self.height) != (clip.width, clip.height) {
                copy.pixels = clip.centered(l, self.width, self.height);
                copy.options.track = Default::default();
                copy.options.mask = Arc::default();
                copy.options.source = Arc::default();
                copy.options.unwarped.clear();
            }
            copy.depth += depth;
            copies.push(copy);
        }
        self.insert_copies(index, depth, copies);
        self.commit_action();
    }
    pub(super) fn insert_copies(&mut self, index: usize, depth: usize, copies: Vec<Layer>) {
        let last = index + copies.len() - 1;
        self.select_layer(self.selected_layer());
        for (n, mut l) in copies.into_iter().enumerate() {
            l.name = self.unique(l.name, None);
            l.extra = l.depth == depth && index + n != last;
            self.state.layers.insert(index + n, l);
        }
        self.state.selected = last;
    }
}
impl LayerClip {
    pub(super) fn max_depth(&self) -> usize {
        self.layers
            .iter()
            .map(|l| l.depth + usize::from(l.folder))
            .max()
            .unwrap_or(0)
    }
    pub(super) fn into_layers(self) -> Vec<Layer> {
        self.layers
    }
    // Keep the original position on equal canvases. Center the selected bounds
    // on other canvases, clipping at the destination edges without scaling.
    fn centered(&self, l: &Layer, w: usize, h: usize) -> Rows {
        let (x, y, x1, y1) = self.area;
        let (sw, sh) = (x1 - x, y1 - y);
        let (cw, ch) = (sw.min(w), sh.min(h));
        let (sx, sy) = (x + (sw - cw) / 2, y + (sh - ch) / 2);
        let (dx, dy) = ((w - cw) / 2, (h - ch) / 2);
        let empty: Arc<[u8]> = vec![0; w * 4].into();
        let mut rows = vec![empty; h];
        if !l.folder {
            for j in 0..ch {
                let src = &l.pixels[sy + j][sx * 4..(sx + cw) * 4];
                if src.chunks_exact(4).any(|p| p[3] != 0) {
                    Arc::make_mut(&mut rows[dy + j])[dx * 4..(dx + cw) * 4].copy_from_slice(src);
                }
            }
        }
        Arc::new(rows)
    }
}
