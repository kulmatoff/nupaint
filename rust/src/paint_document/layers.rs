use super::*;

#[godot_api(secondary)]
impl PaintDocument {
    #[func]
    pub fn layer_count(&self) -> i32 {
        self.state.layers.len() as i32
    }

    #[func]
    pub fn selected_layer(&self) -> i32 {
        self.state.selected as i32
    }

    #[func]
    pub fn select_layer(&mut self, index: i32) {
        if index >= 0 && (index as usize) < self.state.layers.len() {
            for l in &mut self.state.layers {
                l.extra = false;
            }
            self.state.selected = index as usize;
        }
    }

    #[func]
    pub fn layer_name(&self, index: i32) -> GString {
        self.state
            .layers
            .get(index as usize)
            .map(|layer| GString::from(layer.name.as_str()))
            .unwrap_or_default()
    }

    #[func]
    pub fn layer_visible(&self, index: i32) -> bool {
        self.state
            .layers
            .get(index as usize)
            .is_some_and(|layer| layer.visible)
    }

    #[func]
    pub fn layer_opacity(&self) -> f32 {
        self.state.layers[self.state.selected].opacity
    }

    #[func]
    pub fn active_visible(&self) -> bool {
        !self.folder(self.state.selected)
            && self.state.layers[self.state.selected]
                .options
                .source
                .is_empty()
            && self.displayed(self.state.selected)
    }

    #[func]
    pub fn add_layer(&mut self) {
        self.begin_action();

        let number = self.state.layers.iter().filter(|l| !l.folder).count() + 1;
        self.insert_empty(self.unique(format!("Layer {number}"), None));
        self.commit_action();
    }

    // Load the layer's alpha as a binary selection without changing the active layer.
    pub(crate) fn layer_selection_mask(
        &self,
        index: i32,
        perspective: bool,
    ) -> Option<Arc<Vec<u8>>> {
        let i = usize::try_from(index).ok()?;
        self.state.layers.get(i)?;
        let original = &self.state.layers[self.first(i)..=i];
        let mut preview;
        let layers = if perspective {
            original
        } else {
            preview = original.to_vec();
            for l in &mut preview {
                l.options.track.hide_perspective();
            }
            &preview
        };
        let layer = layers.last()?;
        if layer.folder {
            let data = self.composite_layers(
                Rect2i::new(
                    Vector2i::ZERO,
                    Vector2i::new(self.width as i32, self.height as i32),
                ),
                layers,
            );
            return Some(Arc::new(
                data.as_slice()
                    .chunks_exact(4)
                    .map(|p| u8::from(p[3] != 0))
                    .collect(),
            ));
        }
        let pixels = self.layer_render(layer, (0, 0, self.width, self.height));
        Some(Arc::new(
            pixels
                .chunks_exact(4)
                .map(|pixel| u8::from(pixel[3] != 0))
                .collect(),
        ))
    }

    pub(crate) fn clear_pixels(&mut self, mask: &[u8]) {
        self.begin_action();
        for i in self.pixel_targets() {
            self.clear_mask_at(i, mask);
        }
        self.commit_action();
    }

    fn clear_mask_at(&mut self, i: usize, mask: &[u8]) {
        if self.smart(i) || self.is_shape(i) {
            return;
        }
        let pixels = Arc::make_mut(&mut self.state.layers[i].pixels);
        let empty: Arc<[u8]> = vec![0; self.width * 4].into();
        for (y, row) in pixels.iter_mut().enumerate() {
            if mask.is_empty() {
                *row = empty.clone();
                continue;
            }
            let line = &mask[y * self.width..(y + 1) * self.width];
            if !line.contains(&0) {
                *row = empty.clone();
            } else if line.contains(&1) {
                for (pixel, &selected) in Arc::make_mut(row).chunks_exact_mut(4).zip(line) {
                    if selected == 1 {
                        pixel.fill(0);
                    }
                }
            }
        }
    }

    pub(crate) fn transfer_selection(&mut self, mask: &[u8], cut: bool) {
        if mask.len() != self.width * self.height {
            return;
        }
        self.copy_layers(Some(mask), cut);
    }

    #[func]
    pub fn duplicate_layer(&mut self) {
        self.copy_layers(None, false);
    }

    fn copy_layers(&mut self, mask: Option<&[u8]>, cut: bool) {
        let Some(clip) = self.capture_layers(mask.unwrap_or_default()) else {
            return;
        };
        let top = *self.roots().last().unwrap();
        let depth = self.depth(top);
        if clip.max_depth() + depth > super::folders::MAX_DEPTH {
            return;
        }
        self.begin_action();
        if cut && let Some(mask) = mask {
            for i in self.pixel_targets() {
                self.clear_mask_at(i, mask);
            }
        }
        let copies = clip
            .into_layers()
            .into_iter()
            .map(|mut l| {
                l.depth += depth;
                if mask.is_some() && !l.folder {
                    l.name = "Selection".into();
                } else {
                    l.name.push_str(" copy");
                }
                l
            })
            .collect();
        self.insert_copies(top + 1, depth, copies);
        self.commit_action();
    }
    pub(super) fn masked_copy(&self, i: usize, mask: &[u8]) -> Layer {
        let mut copy = layer(
            self.unique("Selection".into(), None),
            false,
            self.width,
            self.height,
        );
        let source = &self.state.layers[i].pixels;
        let rows = Arc::make_mut(&mut copy.pixels);
        for (y, line) in mask.chunks_exact(self.width).enumerate() {
            if !line.contains(&1) {
                continue;
            }
            if !line.contains(&0) {
                rows[y] = source[y].clone();
                continue;
            }
            let dst = Arc::make_mut(&mut rows[y]);
            for (x, &selected) in line.iter().enumerate() {
                if selected == 1 {
                    dst[4 * x..4 * x + 4].copy_from_slice(&source[y][4 * x..4 * x + 4]);
                }
            }
        }
        copy
    }

    #[func]
    pub fn delete_layer(&mut self) {
        self.begin_action();

        for i in self.roots().into_iter().rev() {
            let start = self.first(i);
            self.state.layers.drain(start..=i);
        }

        if self.state.layers.is_empty() {
            self.state
                .layers
                .push(layer("Paint".into(), false, self.width, self.height));
        }

        self.state.selected = self.state.selected.min(self.state.layers.len() - 1);

        self.commit_action();
    }

    #[func]
    pub fn rename_layer(&mut self, name: GString) {
        self.rename_at(self.state.selected as i32, name.to_string());
    }

    pub(crate) fn rename_at(&mut self, index: i32, name: String) {
        if index < 0 || index as usize >= self.state.layers.len() {
            return;
        }
        self.begin_action();
        self.state.layers[index as usize].name = self.unique(name, Some(index as usize));

        self.commit_action();
    }

    #[func]
    pub fn toggle_layer_at(&mut self, index: i32) {
        if index < 0 || index as usize >= self.state.layers.len() {
            return;
        }

        self.begin_action();

        let visible = !self.layer_visible(index);
        for i in self.affected(index) {
            self.state.layers[i].visible = visible;
        }

        self.commit_action();
    }

    #[func]
    pub fn toggle_layer(&mut self) {
        self.begin_action();

        let layer = &mut self.state.layers[self.state.selected];

        layer.visible = !layer.visible;

        self.commit_action();
    }

    pub(crate) fn opacity_at(&self, index: i32) -> f32 {
        self.state.layers[index as usize].opacity
    }

    pub(crate) fn preview_opacity(&mut self, index: i32, value: f32) {
        for i in self.affected(index) {
            let layer = &mut self.state.layers[i];
            layer.opacity = value.clamp(0.0, 1.0);
            if !layer.options.track.alpha.is_empty() {
                layer
                    .options
                    .track
                    .alpha
                    .insert(self.state.time.frame, [layer.opacity]);
            }
        }
    }

    #[func]
    pub fn set_layer_opacity(&mut self, value: f32) {
        self.begin_action();

        self.preview_opacity(self.selected_layer(), value);

        self.commit_action();
    }

    pub(crate) fn place_image(
        &mut self,
        name: String,
        rect: Rect2i,
        pixels: PackedByteArray,
        as_layer: bool,
    ) {
        let name = self.unique(name, (!as_layer).then_some(self.state.selected));
        if as_layer {
            self.begin_action();
            self.insert_empty(name);
        } else {
            self.state.layers[self.state.selected].name = name;
        }
        self.set_layer_region(rect, pixels);
        if as_layer {
            self.commit_action();
        }
    }
}

#[godot_api(secondary)]
impl PaintDocument {
    pub(super) fn unique(&self, name: String, skip: Option<usize>) -> String {
        let taken = |s: &str| {
            self.state
                .layers
                .iter()
                .enumerate()
                .any(|(i, l)| Some(i) != skip && l.name == s)
        };
        if !taken(&name) {
            return name;
        }
        let base = name
            .rsplit_once(' ')
            .filter(|(_, n)| n.parse::<usize>().is_ok())
            .map_or(name.as_str(), |(b, _)| b);
        (2..)
            .map(|n| format!("{base} {n}"))
            .find(|s| !taken(s))
            .unwrap()
    }
    pub(crate) fn focus_member(&mut self, i: usize) {
        if i != self.state.selected && self.chosen(i) {
            self.state.layers[self.state.selected].extra = true;
            self.state.selected = i;
            self.state.layers[i].extra = false;
        }
    }
    pub(crate) fn chosen(&self, i: usize) -> bool {
        i == self.state.selected || self.state.layers[i].extra
    }
    pub(crate) fn targets(&self) -> Vec<usize> {
        (0..self.state.layers.len())
            .filter(|&i| self.chosen(i))
            .collect()
    }
    fn affected(&self, index: i32) -> Vec<usize> {
        if self.chosen(index as usize) {
            self.targets()
        } else {
            vec![index as usize]
        }
    }
    pub(crate) fn blend_mode(&self) -> usize {
        self.state.layers[self.state.selected].blend
    }
    #[func]
    fn set_blend(&mut self, id: i32) {
        if !(0..BLENDS.len() as i32).contains(&id) {
            return;
        }
        self.begin_action();
        for i in self.targets() {
            self.state.layers[i].blend = id as usize;
        }
        self.commit_action();
    }
    #[func]
    fn choose_many(&mut self, index: i32, mode: i32) {
        let i = index as usize;
        if i >= self.state.layers.len() {
            return;
        }
        let old = self.state.selected;

        if mode == 1 {
            if self.chosen(i) {
                if i == old {
                    if let Some(j) = self.targets().into_iter().find(|&j| j != i) {
                        self.state.selected = j;
                        self.state.layers[j].extra = false;
                    }
                }
                self.state.layers[i].extra = false;
            } else {
                self.state.layers[old].extra = true;
                self.state.selected = i;
            }
        } else {
            self.select_layer(index);
            if mode == 2 {
                for j in old.min(i)..=old.max(i) {
                    self.state.layers[j].extra = j != i && self.row_visible(j);
                }
            }
        }
    }
    pub(crate) fn stack(&self) -> impl Iterator<Item = (usize, Rows, f32)> + '_ {
        self.state
            .layers
            .iter()
            .enumerate()
            .filter(|(i, l)| !l.folder && self.displayed(*i))
            .map(|(i, l)| (i, l.pixels.clone(), l.opacity))
    }
    pub(crate) fn replace_rows(&mut self, i: usize, rows: Rows) {
        self.state.layers[i].pixels = rows;
    }
}
