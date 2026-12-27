use super::*;
pub(super) const MAX_CONFIG: usize = 16 * 1024 * 1024;

#[derive(Default, Clone, PartialEq)]
pub(super) struct Options {
    pub track: animation::Track,
    pub unwarped: std::collections::BTreeMap<usize, Rows>,
    pub open: u32,
    pub bypass: bool,
    pub source: Arc<str>,
    pub params: Vec<f32>,
    pub mask: Arc<[u8]>,
    pub mask_disabled: bool,
    pub mask_unlinked: bool,
}
impl PaintDocument {
    pub(super) fn sync_dimensions(&mut self) {
        let rows = &self.state.layers[0].pixels;
        self.height = rows.len();
        self.width = rows[0].len() / 4;
    }
}
#[godot_api(secondary)]
impl PaintDocument {
    #[func]
    pub(crate) fn layer_kind(&self, i: i32) -> GString {
        let l = &self.state.layers[i as usize];
        if l.options.source.as_ref() == "O" {
            "O"
        } else if l.options.source.starts_with('P') {
            "✦"
        } else if l.options.source.starts_with('N') {
            "▧"
        } else if l.options.source.starts_with("T") {
            "T"
        } else if l.options.source.starts_with("M") {
            "◆"
        } else if l.options.source.starts_with("S") {
            "◇"
        } else {
            ""
        }
        .into()
    }
    #[func]
    pub(crate) fn bypassed(&self, i: i32) -> bool {
        self.state.layers[i as usize].options.bypass
    }
    #[func]
    fn toggle_fx(&mut self, i: i32) {
        self.begin_action();
        self.state.layers[i as usize].options.bypass ^= true;
        self.commit_action();
    }
    #[func]
    fn layer_source(&self) -> GString {
        self.state.layers[self.state.selected]
            .options
            .source
            .as_ref()
            .into()
    }
    #[func]
    fn put_art(&mut self, create: bool, name: GString, source: GString, rgba: PackedByteArray) {
        let source = source.to_string();
        if source.len() > MAX_CONFIG || rgba.len() != self.width * self.height * 4 {
            return;
        }
        self.begin_action();
        if create {
            self.insert_empty(self.unique(name.to_string(), None));
        }
        let l = &mut self.state.layers[self.state.selected];
        l.options.source = source.into();
        self.set_layer_pixels(rgba);
        self.commit_action();
    }
    #[func]
    fn open_sections(&self) -> i32 {
        self.state.layers[self.state.selected].options.open as i32
    }
    #[func]
    fn remember_sections(&mut self, flags: i32) {
        self.state.layers[self.state.selected].options.open = flags.max(0) as u32;
    }
    #[func]
    fn shader_params(&self) -> PackedFloat32Array {
        self.state.layers[self.state.selected]
            .options
            .params
            .as_slice()
            .into()
    }
    #[func]
    fn stage_params(&mut self, v: PackedFloat32Array) {
        if v.len() <= 4096
            && v.as_slice()
                .iter()
                .all(|x| x.is_finite() && x.abs() <= 10000.)
        {
            self.begin_action();
            self.state.layers[self.state.selected].options.params = v.as_slice().to_vec();
        }
    }
    #[func]
    fn make_checkpoint(&mut self) {
        self.checkpoint = Some(self.state.clone())
    }
    #[func]
    fn checkpoint_image(&mut self) -> Array<Variant> {
        let Some(mut s) = self.checkpoint.clone() else {
            return varray![];
        };
        std::mem::swap(&mut s, &mut self.state);
        self.sync_dimensions();
        let result = varray![
            self.width as i32,
            self.height as i32,
            &self.flatten().to_variant()
        ];
        self.state = s;
        self.sync_dimensions();
        result
    }
    #[func]
    fn revert_checkpoint(&mut self) {
        if let Some(s) = self.checkpoint.clone() {
            self.begin_action();
            self.state = s;
            self.sync_dimensions();
            self.commit_action()
        }
    }
    #[func]
    pub(crate) fn set_mask(&mut self, mask: PackedByteArray) {
        if !mask.is_empty() && mask.len() != self.width * self.height {
            return;
        }
        self.begin_action();
        let o = &mut self.state.layers[self.state.selected].options;
        o.mask = mask.as_slice().into();
        o.mask_disabled = false;
        o.mask_unlinked = false;
        self.commit_action()
    }
    #[func]
    fn transform_art_sources(&mut self, op: i32, size: Vector2i, offset: Vector2i) {
        if size.x < 1
            || size.y < 1
            || size.x > crate::MAX_DIMENSION
            || size.y > crate::MAX_DIMENSION
        {
            return;
        }
        let (w, h) = (self.width as f64, self.height as f64);
        let m = match op {
            0 => [size.x as f64 / w, 0., 0., size.y as f64 / h, 0., 0.],
            1 => [1., 0., 0., 1., offset.x as f64, offset.y as f64],
            2 => [-1., 0., 0., 1., w, 0.],
            3 => [1., 0., 0., -1., 0., h],
            4 => [0., 1., -1., 0., h, 0.],
            5 => [0., -1., 1., 0., 0., w],
            6 => [-1., 0., 0., -1., w, h],
            _ => return,
        };
        let mut updates = Vec::new();
        for (i, l) in self.state.layers.iter().enumerate() {
            let src = l.options.source.as_ref();
            if !src.starts_with('T') && !src.starts_with('S') {
                continue;
            }
            let Ok(mut data) = serde_json::from_str::<serde_json::Value>(&src[1..]) else {
                continue;
            };
            let Some(obj) = data.as_object_mut() else {
                continue;
            };
            let mut a = [1., 0., 0., 1., 0., 0.];
            if let Some(values) = obj.get("affine").and_then(serde_json::Value::as_array) {
                if values.len() != 6 {
                    continue;
                }
                for (out, value) in a.iter_mut().zip(values) {
                    *out = value.as_f64().unwrap_or(*out);
                }
            }
            let [x, y, z, t, u, v] = m;
            let [a, b, c, d, e, f] = a;
            obj.insert(
                "affine".into(),
                serde_json::json!([
                    x * a + z * b,
                    y * a + t * b,
                    x * c + z * d,
                    y * c + t * d,
                    x * e + z * f + u,
                    y * e + t * f + v
                ]),
            );
            let source = format!("{}{}", &src[..1], data);
            if source.len() <= MAX_CONFIG {
                updates.push((i, source));
            }
        }
        if !updates.is_empty() {
            self.begin_action();
            for (i, source) in updates {
                self.state.layers[i].options.source = source.into();
            }
        }
    }
    #[func]
    fn image_operation(&mut self, op: i32, size: Vector2i, offset: Vector2i) {
        if size.x < 1
            || size.y < 1
            || size.x > crate::MAX_DIMENSION
            || size.y > crate::MAX_DIMENSION
        {
            return;
        }
        let (w, h) = (self.width as i32, self.height as i32);
        let map = |x: i32, y: i32| match op {
            0 => (x * w / size.x, y * h / size.y),
            1 => (x - offset.x, y - offset.y),
            2 => (w - 1 - x, y),
            3 => (x, h - 1 - y),
            4 => (y, h - 1 - x),
            5 => (w - 1 - y, x),
            _ => (w - 1 - x, h - 1 - y),
        };
        let convert = |rows: &Rows| -> Rows {
            Arc::new(
                (0..size.y)
                    .map(|y| {
                        let mut line = vec![0; size.x as usize * 4];
                        for (x, p) in line.chunks_exact_mut(4).enumerate() {
                            let (a, b) = map(x as i32, y);
                            if (0..w).contains(&a) && (0..h).contains(&b) {
                                p.copy_from_slice(
                                    &rows[b as usize][a as usize * 4..a as usize * 4 + 4],
                                );
                            }
                        }
                        Arc::from(line)
                    })
                    .collect(),
            )
        };
        self.begin_action();
        self.transform_art_sources(op, size, offset);
        for l in &mut self.state.layers {
            for rows in l.options.unwarped.values_mut() {
                *rows = convert(rows);
            }
            for rows in l.options.track.cels.values_mut() {
                *rows = convert(rows);
            }
            l.pixels = convert(&l.pixels);
            if !l.options.mask.is_empty() {
                let mut mask = Vec::new();
                for y in 0..size.y {
                    for x in 0..size.x {
                        let (a, b) = map(x, y);
                        mask.push(if (0..w).contains(&a) && (0..h).contains(&b) {
                            l.options.mask[(b * w + a) as usize]
                        } else {
                            0
                        });
                    }
                }
                l.options.mask = mask.into();
            }
        }
        self.sync_dimensions();
        self.commit_action();
    }
}
#[godot_api(secondary)]
impl PaintDocument {
    #[func]
    fn mask_below(&mut self) {
        let i = self.state.selected;
        if i == 0 || self.folder(i) {
            return;
        }
        let mask: Vec<u8> = self.state.layers[i - 1]
            .pixels
            .iter()
            .flat_map(|r| r.chunks_exact(4).map(|p| p[3]))
            .collect();
        self.set_mask(mask.as_slice().into());
    }
    #[func]
    fn preview_retro(
        &mut self,
        mut pixels: PackedByteArray,
        create: bool,
        source: GString,
    ) -> PackedByteArray {
        if pixels.len() != self.width * self.height * 4 {
            return PackedByteArray::new();
        }
        if create {
            let mut layer = self.state.layers[self.state.selected].clone();
            layer.options.source = source.to_string().into();
            layer.options.mask = Arc::default();
            set_retro(&mut layer);
            if let Some(data) = self.project_art(&layer, (0, 0, self.width, self.height)) {
                return data.as_slice().into();
            }
            let (fx, filters, params) = retro_3d();
            filters.render(
                pixels.as_mut_slice(),
                self.width,
                self.height,
                0.,
                fx,
                &params,
            );
        } else {
            self.begin_action();
            set_retro(&mut self.state.layers[self.state.selected]);
        }
        pixels
    }
    #[func]
    fn render_art(
        &mut self,
        create: bool,
        name: GString,
        source: GString,
        rgba: PackedByteArray,
        preset: i32,
    ) {
        if rgba.len() != self.width * self.height * 4 || source.to_string().len() > MAX_CONFIG {
            return;
        }
        self.begin_action();
        if create {
            self.insert_empty(self.unique(name.to_string(), None));
        }
        let l = &mut self.state.layers[self.state.selected];
        match preset {
            4 => set_retro(l),
            1 => {
                l.fx.radius = 3;
                l.fx.rgba = [0, 0, 0, 255];
            }
            2 | 3 => {
                let (id, values) = if preset == 2 {
                    (19, [10., 500., 1., 0.])
                } else {
                    (20, [0., 25., 0., 55.])
                };
                l.filters.passes.retain(|p| p.id != id);
                l.filters.passes.push(filters::Pass {
                    id,
                    animate: 0,
                    values,
                });
            }
            _ => {}
        }
        self.put_art(false, GString::new(), source, rgba);
    }
}
impl PaintDocument {
    pub(crate) fn mask_surface(&self) -> Rows {
        let mask = &self.state.layers[self.state.selected].options.mask;
        if mask.len() != self.width * self.height {
            return layer(String::new(), true, self.width, self.height).pixels;
        }
        let mut cache = self.mask_cache.borrow_mut();
        if let Some(c) = cache.as_ref()
            && std::ptr::eq(c.source.as_ptr(), Arc::as_ptr(mask))
            && c.rows.len() == self.height
        {
            return c.rows.clone();
        }
        let rows: Rows = Arc::new(mask.chunks_exact(self.width).map(masks::gray_row).collect());
        *cache = Some(masks::Surface {
            source: Arc::downgrade(mask),
            rows: rows.clone(),
        });
        rows
    }
    pub(crate) fn write_mask(&mut self, area: Rect2i, data: PackedByteArray, selection: &[u8]) {
        let Some((x, y, x1, y1)) = bounds(area, self.width, self.height) else {
            return;
        };
        let mask = &mut self.state.layers[self.state.selected].options.mask;
        if mask.is_empty() {
            *mask = vec![255; self.width * self.height].into()
        }
        let cached = self
            .mask_cache
            .get_mut()
            .take()
            .filter(|c| std::ptr::eq(c.source.as_ptr(), Arc::as_ptr(mask)));
        let dest = Arc::make_mut(mask);
        for (j, row) in data
            .as_slice()
            .chunks_exact((x1 - x) * 4)
            .take(y1 - y)
            .enumerate()
        {
            for (i, p) in row.chunks_exact(4).enumerate() {
                let k = (j + y) * self.width + x + i;
                if selection.is_empty() || selection[k] != 0 {
                    dest[k] = masks::luminance(p);
                }
            }
        }
        if let Some(mut c) = cached {
            let rows = Arc::make_mut(&mut c.rows);
            for j in y..y1 {
                rows[j] = masks::gray_row(&dest[j * self.width..(j + 1) * self.width]);
            }
            c.source = Arc::downgrade(mask);
            self.mask_cache.get_mut().replace(c);
        }
    }
}
#[godot_api(secondary)]
impl PaintDocument {
    #[func]
    fn editable_source(&self, i: i32) -> GString {
        let l = &self.state.layers[i as usize];
        l.options.source.as_ref().into()
    }
    #[func]
    fn stage_source(&mut self, i: i32, source: GString) {
        let source = source.to_string();
        if source.len() > MAX_CONFIG {
            return;
        }
        self.begin_action();
        let l = &mut self.state.layers[i as usize];
        l.options.source = source.into();
    }
}
#[godot_api(secondary)]
impl PaintDocument {
    #[func]
    fn preview_revision(&self) -> i64 {
        self.revision() as i64
    }
}

#[godot_api(secondary)]
impl PaintDocument {
    #[func]
    fn import_static_image(&mut self, data: PackedByteArray) {
        if data.len() != self.width * self.height * 4 {
            return;
        }
        self.begin_action();
        self.insert_empty(self.unique("API image".into(), None));
        self.set_layer_pixels(data);
        self.commit_action();
    }
}

pub(super) fn set_retro(layer: &mut Layer) {
    (layer.fx, layer.filters, layer.options.params) = retro_3d();
    layer.options.bypass = false;
}

// Order slots use the two basic effects followed by the filter IDs.
fn retro_3d() -> (Effects, Filters, Vec<f32>) {
    let fx = Effects {
        block: 5,
        sharp: true,
        threshold: 63,
        radius: 12,
        placement: 0,
        rgba: [0, 0, 0, 255],
    };
    let pass = |id, values| filters::Pass {
        id,
        animate: 0,
        values,
    };
    let filters = Filters {
        passes: vec![
            pass(1, [6., 0., 0., 0.]),
            pass(19, [28., 647., 0., 0.]),
            pass(20, [0., 16., 0., 55.]),
            pass(21, [-25., 50., 76., 40.]),
        ],
        ..Default::default()
    };
    let mut params = vec![-1.; 32];
    params[..5].copy_from_slice(&[((1 << 3) | (1 << 6) | (1 << 7)) as f32, 0., 100., 150., 15.]);
    for (rank, id) in [1, 23, 21, 0, 22, 3].into_iter().enumerate() {
        params[5 + id] = rank as f32;
    }
    (fx, filters, params)
}
