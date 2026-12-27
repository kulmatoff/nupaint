use super::*;

#[godot_api(secondary)]
impl PaintDocument {
    pub(crate) fn needs_blend_preview(&self) -> bool {
        self.has_effects() || self.state.layers.iter().any(|l| l.visible && l.blend != 0)
    }
    pub(crate) fn preview_motion(
        &self,
        indices: impl Iterator<Item = usize>,
        rect: Rect2,
        key: PoseKey,
        grouped: bool,
        perspective: bool,
    ) -> PackedByteArray {
        let mut layers = self.state.layers.clone();
        for i in indices {
            let (rect, key) = if grouped {
                self.group_motion(i, rect, key)
            } else {
                (rect, key)
            };
            layers[i].follow_mask(self.width, self.state.time.frame, rect, key);
            let t = &mut layers[i].options.track;
            t.rect = Some(rect);
            t.poses.clear();
            t.base = key;
            t.wave = [0., 0., 0., 1., 0.];
        }
        self.view_layers(layers, perspective)
    }
    fn view_layers(&self, mut layers: Vec<Layer>, perspective: bool) -> PackedByteArray {
        if !perspective {
            for l in &mut layers {
                l.options.track.hide_perspective();
            }
        }
        self.composite_layers(
            Rect2i::from_components(0, 0, self.width as i32, self.height as i32),
            &layers,
        )
    }
    pub(crate) fn canvas_region(&self, rect: Rect2i, perspective: bool) -> PackedByteArray {
        if perspective
            || !self
                .state
                .layers
                .iter()
                .any(|l| l.options.track.rect.is_some())
        {
            return self.flatten_region(rect);
        }
        let mut layers = self.state.layers.clone();
        for layer in &mut layers {
            layer.options.track.hide_perspective();
        }
        self.composite_layers(rect, &layers)
    }
    pub(crate) fn preview_composite(&self, changes: &[(usize, Rows)]) -> PackedByteArray {
        let mut layers = self.state.layers.clone();
        for (i, rows) in changes {
            layers[*i].pixels = rows.clone();
            layers[*i].options.track.rect = None;
            layers[*i].options.source = Arc::default();
        }
        self.composite_layers(
            Rect2i::new(
                Vector2i::ZERO,
                Vector2i::new(self.width as i32, self.height as i32),
            ),
            &layers,
        )
    }
    pub(crate) fn static_stack(&self, start: usize, end: usize) -> Option<PackedByteArray> {
        let layers = &self.state.layers[start..end];
        layers.iter().any(|l| l.visible).then(|| {
            self.composite_layers(
                Rect2i::new(
                    Vector2i::ZERO,
                    Vector2i::new(self.width as i32, self.height as i32),
                ),
                layers,
            )
        })
    }
    pub(crate) fn solid_composite(&self) -> Option<Color> {
        if self.has_effects() {
            return None;
        }
        for layer in self.state.layers.iter().rev() {
            if !layer.visible || layer.opacity <= 0.0 {
                continue;
            }
            let first = layer.pixels.first()?;
            if !layer.pixels.iter().all(|row| Arc::ptr_eq(row, first))
                || !first.chunks_exact(4).all(|pixel| pixel == &first[..4])
            {
                return None;
            }
            if layer.blend == 0 && first[3] == 255 && layer.opacity >= 1.0 {
                break;
            }
        }
        let sample = self.flatten_region(Rect2i::new(Vector2i::ZERO, Vector2i::ONE));
        let pixel = sample.as_slice();
        Some(Color::from_rgba8(pixel[0], pixel[1], pixel[2], pixel[3]))
    }

    #[func]
    pub fn flatten_region(&self, rect: Rect2i) -> PackedByteArray {
        self.composite_layers(rect, &self.state.layers)
    }

    pub(super) fn composite_layers(&self, rect: Rect2i, layers: &[Layer]) -> PackedByteArray {
        let Some((x0, y0, x1, y1)) = bounds(rect, self.width, self.height) else {
            return PackedByteArray::new();
        };

        let mut output = PackedByteArray::new();
        output.resize((x1 - x0) * (y1 - y0) * 4);
        let bytes = output.as_mut_slice();
        if let [layer] = layers
            && layer.visible
            && layer.opacity == 1.
            && layer.blend == 0
            && !layer.folder
            && (layer.fx.enabled() || layer.filters.active())
        {
            let rendered = self.composite_source(layer, (x0, y0, x1, y1));
            for (dst, src) in bytes.chunks_exact_mut(4).zip(rendered.chunks_exact(4)) {
                // Compositing onto transparent black drops hidden RGB.
                let pixel = u32::from_le_bytes(src.try_into().unwrap());
                dst.copy_from_slice(&if pixel >> 24 == 0 { 0 } else { pixel }.to_le_bytes());
            }
            return output;
        }
        bytes.fill(0);
        self.draw_stack((x0, y0, x1, y1), layers, bytes);
        output
    }
    fn draw_stack(&self, area: (usize, usize, usize, usize), layers: &[Layer], output: &mut [u8]) {
        let (x0, y0, x1, y1) = area;
        let height = y1 - y0;
        let row_bytes = (x1 - x0) * 4;
        let Some(last) = layers.last() else {
            return;
        };
        let mut first = 0;
        let mut siblings = layers
            .iter()
            .enumerate()
            .filter(|(_, l)| l.depth == last.depth)
            .map(|(index, l)| {
                let children = &layers[first..index];
                first = index + 1;
                (l, children)
            })
            .peekable();
        while let Some((layer, children)) = siblings.next() {
            let (opacity, mode) = (layer.opacity, layer.blend);
            if !layer.visible || opacity <= 0. {
                while siblings.next_if(|(l, _)| l.clipped).is_some() {}
                continue;
            }
            let has_clips = siblings.peek().is_some_and(|(l, _)| l.clipped);
            if layer.folder
                && !has_clips
                && opacity == 1.
                && mode == 0
                && (layer.options.mask.is_empty() || layer.options.mask_disabled)
                && !layer.fx.enabled()
                && !layer.filters.active()
            {
                self.draw_stack(area, children, output);
                continue;
            }
            let render = |l: &Layer, contents: &[Layer]| {
                if l.folder {
                    self.group_render(l, contents, area)
                } else {
                    self.composite_source(l, area)
                }
            };
            let rendered = if has_clips {
                let mut base = render(layer, children);
                while let Some((clip, contents)) = siblings.next_if(|(l, _)| l.clipped) {
                    if clip.visible && clip.opacity > 0. {
                        clip_onto(&mut base, &render(clip, contents), clip.blend, clip.opacity);
                    }
                }
                Some(base)
            } else if !layer.options.mask.is_empty()
                || layer.options.track.rect.is_some()
                || layer.folder
                || layer.fx.enabled()
                || layer.filters.active()
            {
                Some(render(layer, children))
            } else {
                None
            };
            for row in 0..height {
                let source_offset = x0 * 4;

                let destination_offset = row * row_bytes;

                let source = if let Some(buf) = &rendered {
                    &buf[destination_offset..destination_offset + row_bytes]
                } else {
                    &layer.pixels[y0 + row][source_offset..source_offset + row_bytes]
                };

                let destination = &mut output[destination_offset..destination_offset + row_bytes];

                for (dst, src) in destination.chunks_exact_mut(4).zip(source.chunks_exact(4)) {
                    if src[3] == 0 {
                        continue;
                    }

                    if mode == 0 && src[3] == 255 && opacity >= 1.0 {
                        dst.copy_from_slice(src);
                        continue;
                    }

                    let alpha = src[3] as f32 / 255.0 * opacity;

                    let mut color = [0., 0., 0.];
                    for i in 0..3 {
                        let s = src[i] as f32 / 255.;
                        let b = dst[i] as f32 / 255.;
                        color[i] = s + (blend(mode, b, s) - s) * (dst[3] as f32 / 255.);
                    }
                    composite_pixel(dst, color, alpha);
                }
            }
        }
    }

    fn merged_rows(&self, layers: &[Layer], previous: Option<&Rows>) -> Rows {
        let mut rows = Vec::with_capacity(self.height);
        let strip = if layers.iter().any(Layer::needs_full_render) {
            self.height
        } else {
            64
        };
        for y in (0..self.height).step_by(strip) {
            let rect = Rect2i::from_components(
                0,
                y as i32,
                self.width as i32,
                (self.height - y).min(strip) as i32,
            );
            let data = self.composite_layers(rect, layers);
            for row in data.as_slice().chunks_exact(self.width * 4) {
                // Reuse unchanged scanlines without coupling edits across drawings.
                let old = previous
                    .map(|p| &p[rows.len()])
                    .filter(|old| old.as_ref() == row);
                rows.push(old.cloned().unwrap_or_else(|| Arc::from(row)));
            }
        }
        Arc::new(rows)
    }

    pub(super) fn merge_range(&mut self, first: usize, last: usize, name: String) {
        let layers = &self.state.layers[first..=last];
        let mut options = studio::Options::default();
        let time = self.state.time;
        let pixels = if layers
            .iter()
            .any(|l| l.continuous_animation() || !l.options.track.cels.is_empty())
        {
            // Keep held drawings sparse. Interpolated properties and procedural
            // effects need a raster drawing at every evaluated frame.
            let mut keys = std::collections::BTreeSet::from([0]);
            if layers.iter().any(Layer::continuous_animation) {
                let end = layers
                    .iter()
                    .fold(time.count, |end, l| end.max(l.animation_end()));
                keys.extend(0..end);
            } else {
                keys.extend(
                    layers
                        .iter()
                        .flat_map(|l| l.options.track.cels.keys().copied()),
                );
            }
            // Seek a private snapshot so other layers and the playhead never move.
            let mut snapshot = self.timeline_snapshot();
            let mut doc = snapshot.bind_mut();
            doc.state.layers.truncate(last + 1);
            doc.state.layers.drain(..first);
            doc.state.selected = 0;
            doc.state.sync_cels();
            let cels = &mut options.track.cels;
            for frame in keys {
                doc.state.seek(frame);
                let previous = cels.last_key_value().map(|(_, rows)| rows);
                let rows = doc.merged_rows(&doc.state.layers, previous);
                cels.insert(frame, rows);
            }
            cels.range(..=time.frame).next_back().unwrap().1.clone()
        } else {
            self.merged_rows(layers, None)
        };
        self.begin_action();
        self.state.layers.splice(
            first..=last,
            [Layer {
                options,
                filters: Filters::default(),
                fx: Effects::default(),
                folder: false,
                collapsed: false,
                clipped: false,
                extra: false,
                depth: self.depth(last),
                blend: 0,
                name,
                visible: true,
                opacity: 1.0,
                pixels,
            }],
        );
        self.select_layer(first as i32);
        self.commit_action();
    }

    pub(crate) fn can_merge_down(&self, i: usize) -> bool {
        let selected = self.roots();
        if selected.len() > 1 {
            let parent = self.parent_index(selected[0]);
            return selected
                .iter()
                .all(|&j| self.parent_index(j) == parent && self.state.layers[j].visible);
        }
        i > 0
            && self.state.layers[i - 1..=i]
                .iter()
                .all(|l| l.visible && !l.folder && l.depth == self.depth(i))
    }
    #[func]
    pub fn merge_down(&mut self) {
        let i = self.state.selected;
        if !self.can_merge_down(i) {
            return;
        }
        let selected = self.roots();
        if selected.len() > 1 {
            self.begin_action();
            let end = *selected.last().unwrap();
            let mut stack = Vec::new();
            for &j in selected.iter().rev() {
                let start = self.first(j);
                stack.extend(self.state.layers.drain(start..=j).rev());
            }
            let first = end + 1 - stack.len();
            self.state
                .layers
                .splice(first..first, stack.into_iter().rev());
            self.merge_range(first, end, "Merged".into());
            return;
        }
        self.merge_range(i - 1, i, self.state.layers[i - 1].name.clone());
    }

    #[func]
    pub fn flatten_image(&mut self) {
        if self.state.layers.len() < 2 || !self.state.layers.iter().any(|l| l.visible) {
            return;
        }
        self.merge_range(0, self.state.layers.len() - 1, "Flattened".into());
    }

    #[func]
    pub fn flatten(&self) -> PackedByteArray {
        self.flatten_region(Rect2i::new(
            Vector2i::new(0, 0),
            Vector2i::new(self.width as i32, self.height as i32),
        ))
    }
}

// Source atop the isolated base. Its alpha is used exactly once, when
// the complete clipping stack is composited over the rest of the image.
fn clip_onto(base: &mut [u8], source: &[u8], mode: usize, opacity: f32) {
    for (dst, src) in base.chunks_exact_mut(4).zip(source.chunks_exact(4)) {
        if dst[3] == 0 || src[3] == 0 {
            continue;
        }
        let a = opacity * src[3] as f32 / 255.;
        for c in 0..3 {
            let b = dst[c] as f32 / 255.;
            let s = src[c] as f32 / 255.;
            dst[c] = ((b + a * (blend(mode, b, s) - b)) * 255.).round() as u8;
        }
    }
}

fn blend(mode: usize, b: f32, s: f32) -> f32 {
    match mode {
        1 => b * s,
        2 => b + s - b * s,
        3 => {
            if b <= 0.5 {
                2. * b * s
            } else {
                1. - 2. * (1. - b) * (1. - s)
            }
        }
        4 => b.min(s),
        5 => b.max(s),
        6 => (b - s).abs(),
        7 => (b + s).min(1.),
        8 => blend(3, s, b),
        _ => s,
    }
}

#[cfg(test)]
mod tests {
    use super::{blend, clip_onto};
    #[test]
    fn clipping_keeps_the_original_silhouette() {
        let mut base = [0, 0, 0, 0, 0, 0, 255, 128, 0, 0, 255, 255];
        clip_onto(&mut base, &[255, 0, 0, 255].repeat(3), 0, 1.);
        assert_eq!(base, [0, 0, 0, 0, 255, 0, 0, 128, 255, 0, 0, 255]);
        clip_onto(&mut base, &[0, 255, 0, 128].repeat(3), 0, 1.);
        assert_eq!(&base[4..8], &[127, 128, 0, 128]);
    }
    #[test]
    fn overlay_uses_backdrop_for_both_branches() {
        assert_eq!(blend(3, 0.25, 0.75), 0.375);
        assert_eq!(blend(3, 0.75, 0.25), 0.625);
        assert_eq!(blend(3, 0.75, 0.5), 0.75);
    }
}
