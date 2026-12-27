use super::*;
use std::sync::Weak;

// A layer with a global filter must be evaluated before cropping to a tile.
// Keep only its unblended result. Opacity, clipping and sibling order are
// still applied by draw_stack on every update.
const LIMIT: usize = 64 * 1024 * 1024;
const MAX_ENTRIES: usize = 32;
type Area = (usize, usize, usize, usize);

impl Layer {
    pub(super) fn needs_full_render(&self) -> bool {
        self.options.track.rect.is_some()
            || self.filters.active()
            || self.fx.enabled() && !self.options.params.is_empty()
    }
}

pub(super) struct Entry {
    // Arc::make_mut detaches weak references on a write, including when
    // painting inside one transaction without a new document revision.
    rows: Weak<Vec<Arc<[u8]>>>,
    source: Weak<str>,
    mask: Weak<[u8]>,
    mask_disabled: bool,
    rect: Option<Rect2>,
    pose: PoseKey,
    time: animation::Timing,
    fx: Effects,
    filters: Filters,
    params: Vec<f32>,
    size: (usize, usize),
    pixels: Vec<u8>,
}

impl Entry {
    fn matches(&self, l: &Layer, time: animation::Timing, size: (usize, usize)) -> bool {
        self.size == size
            && self.time == time
            && std::ptr::eq(self.rows.as_ptr(), Arc::as_ptr(&l.pixels))
            && std::ptr::eq(self.source.as_ptr(), Arc::as_ptr(&l.options.source))
            && std::ptr::eq(self.mask.as_ptr(), Arc::as_ptr(&l.options.mask))
            && self.mask_disabled == l.options.mask_disabled
            && self.fx == l.fx
            && self.filters == l.filters
            && self.params == l.options.params
            && self.rect == l.options.track.rect
            && self.pose == l.options.track.pose(time.frame)
    }

    fn crop(&self, (x, y, x1, y1): Area) -> Vec<u8> {
        let mut out = Vec::with_capacity((x1 - x) * (y1 - y) * 4);
        for row in y..y1 {
            let start = (row * self.size.0 + x) * 4;
            out.extend_from_slice(&self.pixels[start..start + (x1 - x) * 4]);
        }
        out
    }
}

impl PaintDocument {
    pub(crate) fn edit_requires_full_frame(&self) -> bool {
        // A transform/filter on the edited layer or a filtered folder can
        // propagate a local change outside the stroke's bounding rectangle.
        let mut count = 0;
        for (i, l) in self.state.layers.iter().enumerate() {
            if !l.visible || !l.needs_full_render() {
                continue;
            }
            if l.folder || i == self.state.selected {
                return true;
            }
            count += 1;
        }
        // Avoid repeatedly evicting and rebuilding the same layers per tile.
        count > MAX_ENTRIES || count * self.width * self.height * 4 > LIMIT
    }

    pub(super) fn composite_source(&self, l: &Layer, area: Area) -> Vec<u8> {
        let bytes = self.width * self.height * 4;
        if !l.needs_full_render() || l.options.bypass || bytes > LIMIT {
            return self.layer_render(l, area);
        }
        let time = self.state.time;
        let size = (self.width, self.height);
        {
            let mut cache = self.render_cache.borrow_mut();
            if let Some(index) = cache.iter().position(|e| e.matches(l, time, size)) {
                let entry = cache.remove(index);
                let out = entry.crop(area);
                cache.push(entry);
                return out;
            }
        }
        // Artwork rendering can call back into Godot. Do not hold a borrow across it.
        let pixels = self.layer_render(l, (0, 0, self.width, self.height));
        let entry = Entry {
            rows: Arc::downgrade(&l.pixels),
            source: Arc::downgrade(&l.options.source),
            mask_disabled: l.options.mask_disabled,
            mask: Arc::downgrade(&l.options.mask),
            rect: l.options.track.rect,
            pose: l.options.track.pose(time.frame),
            time,
            fx: l.fx,
            filters: l.filters.clone(),
            params: l.options.params.clone(),
            size,
            pixels,
        };
        let mut cache = self.render_cache.borrow_mut();
        cache.retain(|e| e.size == size && e.rows.strong_count() > 0);
        while cache.len() >= MAX_ENTRIES || (cache.len() + 1) * bytes > LIMIT {
            cache.remove(0);
        }
        let out = entry.crop(area);
        cache.push(entry);
        out
    }
}
