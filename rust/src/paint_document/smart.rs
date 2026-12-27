use super::*;
use std::collections::BTreeMap;

fn raster(track: &animation::Track, rows: &Rows, frame: usize) -> Rows {
    let width = rows[0].len() / 4;
    let Some(pixels) = track.render(rows, frame, (0, 0, width, rows.len())) else {
        return rows.clone();
    };
    Arc::new(pixels.chunks_exact(width * 4).map(Arc::from).collect())
}

impl PaintDocument {
    pub(crate) fn smart(&self, i: usize) -> bool {
        self.state.layers[i].options.source.as_ref() == "O"
    }
    pub(crate) fn can_warp(&self) -> bool {
        let i = self.state.selected;
        self.active_visible() || (self.smart(i) && self.displayed(i))
    }
    pub(crate) fn remember_warp(&mut self, i: usize) {
        if !self.smart(i) {
            return;
        }
        let f = self.state.time.frame;
        let l = &mut self.state.layers[i];
        let key = l
            .options
            .track
            .cels
            .range(..=f)
            .next_back()
            .map_or(0, |(&k, _)| k);
        l.options
            .unwarped
            .entry(key)
            .or_insert_with(|| l.pixels.clone());
    }
    // Rasterize geometry alone. Layer masks, opacity and shaders remain live.
    pub(crate) fn raster_motion(&mut self, i: usize, current_only: bool) {
        let time = self.state.time;
        let layer = &mut self.state.layers[i];
        let t = &mut layer.options.track;
        if t.rect.is_none() {
            return;
        }
        let animated = !t.poses.is_empty() || t.wave[..3] != [0.; 3];
        if !current_only && (animated || !t.cels.is_empty()) {
            let mut frames = BTreeMap::new();
            if animated {
                let end = time.count.max(
                    1 + t
                        .cels
                        .keys()
                        .chain(t.poses.keys())
                        .copied()
                        .max()
                        .unwrap_or(0),
                );
                for f in 0..end {
                    let src = t
                        .cels
                        .range(..=f)
                        .next_back()
                        .map_or(&layer.pixels, |(_, v)| v);
                    frames.insert(f, raster(t, src, f));
                }
            } else {
                for (&f, src) in &t.cels {
                    frames.insert(f, raster(t, src, f));
                }
            }
            layer.pixels = frames.range(..=time.frame).next_back().unwrap().1.clone();
            t.cels = frames;
        } else {
            layer.pixels = raster(t, &layer.pixels, time.frame);
        }
        t.rect = None;
        t.base = REST;
        t.poses.clear();
        t.curves.retain(|&(id, _), _| id != 1);
        t.wave = [0., 0., 0., 24., 0.];
    }
    pub(crate) fn commit_geometry(&mut self, i: usize, r: Rect2, key: PoseKey) {
        let l = &self.state.layers[i];
        let raster_layer = l.options.source.is_empty();
        let t = &l.options.track;
        let animated = !t.poses.is_empty() || t.wave[..3] != [0.; 3];
        let was_live = t.rect.is_some();
        self.state.layers[i].follow_mask(self.width, self.state.time.frame, r, key);
        self.set_motion(i, r, key);
        if raster_layer && (!animated || key[5..].iter().any(|&v| v != 0.)) {
            self.raster_motion(i, !was_live);
        }
    }
    // Older projects can already have a live perspective on an ordinary image.
    pub(crate) fn prepare_raster_paint(&mut self) -> bool {
        let i = self.state.selected;
        if self.state.layers[i].options.source.is_empty() && self.has_perspective() {
            self.raster_motion(i, false);
            return true;
        }
        false
    }
}
#[godot_api(secondary)]
impl PaintDocument {
    #[func]
    fn convert_smart(&mut self) {
        let i = self.state.selected;
        if self.folder(i) || !self.state.layers[i].options.source.is_empty() {
            return;
        }
        self.begin_action();
        self.state.layers[i].options.source = Arc::from("O");
        self.commit_action();
    }
    #[func]
    fn reset_smart_warp(&mut self) {
        let i = self.state.selected;
        if !self.smart(i) {
            return;
        }
        self.begin_action();
        let l = &mut self.state.layers[i];
        for (key, rows) in std::mem::take(&mut l.options.unwarped) {
            if l.options.track.cels.is_empty() {
                l.pixels = rows;
            } else if let Some(cel) = l.options.track.cels.get_mut(&key) {
                *cel = rows;
            }
        }
        self.state.seek(self.state.time.frame);
        self.commit_action();
    }
}
