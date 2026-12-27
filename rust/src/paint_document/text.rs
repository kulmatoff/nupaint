use super::*;

impl PaintDocument {
    pub(crate) fn artwork_source(&self, i: usize) -> Option<GString> {
        let s = &self.state.layers[i].options.source;
        (s.as_ref() == "O"
            || s.starts_with('T')
            || s.starts_with('S')
            || s.starts_with('M')
            || s.starts_with('P')
            || s.starts_with('N'))
        .then(|| GString::from(s.as_ref()))
    }
}

#[godot_api(secondary)]
impl PaintDocument {
    #[func]
    fn rasterize_artwork(&mut self) {
        let i = self.state.selected;
        if self.state.layers[i].options.source.is_empty() {
            return;
        }
        self.begin_action();
        if self.is_shape(i) {
            self.raster_shape(i);
        } else if self.smart(i) {
            self.raster_motion(i, false);
        }
        self.state.layers[i].options.unwarped.clear();
        self.state.layers[i].options.source = Arc::default();
        self.commit_action();
    }

    // TextServer supplies shaped glyphs and alpha atlases at the requested resolution.
    // Transform the glyph rectangles, never a previously transformed layer bitmap.
    #[func]
    pub(crate) fn draw_text_run(
        size: Vector2i,
        transform: Transform2D,
        clip: Rect2,
        atlases: Array<PackedByteArray>,
        commands: PackedFloat32Array,
    ) -> PackedByteArray {
        let maps: Vec<_> = atlases.iter_shared().collect();
        let commands: Vec<_> = commands
            .as_slice()
            .chunks_exact(14)
            .map(TextCommand::from_slice)
            .collect();
        Self::draw_text_native(size, transform, clip, &maps, &commands)
    }
}

pub(crate) struct TextCommand {
    pub atlas: usize,
    pub stride: usize,
    pub uv: [usize; 4],
    pub position: [f32; 2],
    pub extent: [f32; 2],
    pub rgba: [f32; 4],
}
impl TextCommand {
    fn from_slice(c: &[f32]) -> Self {
        Self {
            atlas: c[0] as usize,
            stride: c[1] as usize,
            uv: [c[2] as usize, c[3] as usize, c[4] as usize, c[5] as usize],
            position: [c[6], c[7]],
            extent: [c[8], c[9]],
            rgba: [c[10], c[11], c[12], c[13]],
        }
    }
}
impl PaintDocument {
    pub(crate) fn draw_text_native(
        size: Vector2i,
        transform: Transform2D,
        clip: Rect2,
        maps: &[PackedByteArray],
        commands: &[TextCommand],
    ) -> PackedByteArray {
        let mut result = PackedByteArray::new();
        if size.x < 1
            || size.y < 1
            || size.x > crate::MAX_DIMENSION
            || size.y > crate::MAX_DIMENSION
            || transform.determinant().abs() < 1e-10
        {
            return result;
        }
        let inv = transform.affine_inverse();
        result.resize(size.x as usize * size.y as usize * 4);
        let pixels = result.as_mut_slice();
        pixels.fill(0);
        for cmd in commands {
            let Some(map) = maps.get(cmd.atlas) else {
                continue;
            };
            let stride = cmd.stride;
            let [u, v, w, h] = cmd.uv;
            if stride == 0
                || w == 0
                || h == 0
                || w > stride
                || u > stride - w
                || v.saturating_add(h) > map.len() / 2 / stride
            {
                continue;
            }
            let start = Vector2::new(cmd.position[0], cmd.position[1]);
            let extent = Vector2::new(cmd.extent[0], cmd.extent[1]);
            if extent.x <= 0. || extent.y <= 0. {
                continue;
            }
            let left = transform * start;
            let dx = transform.a * extent.x;
            let dy = transform.b * extent.y;
            let mut lo = left;
            let mut hi = left;
            for pt in [left + dx, left + dy, left + dx + dy] {
                lo = Vector2::new(lo.x.min(pt.x), lo.y.min(pt.y));
                hi = Vector2::new(hi.x.max(pt.x), hi.y.max(pt.y));
            }
            let rgb = [cmd.rgba[0], cmd.rgba[1], cmd.rgba[2]];
            for y in lo.y as usize..(hi.y.ceil() as usize).min(size.y as usize) {
                for x in lo.x as usize..(hi.x.ceil() as usize).min(size.x as usize) {
                    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                    let p = Vector2::new(
                        inv.a.x * px + inv.b.x * py + inv.origin.x,
                        inv.a.y * px + inv.b.y * py + inv.origin.y,
                    );
                    if p.x < clip.position.x
                        || p.y < clip.position.y
                        || p.x >= clip.position.x + clip.size.x
                        || p.y >= clip.position.y + clip.size.y
                    {
                        continue;
                    }
                    let q = Vector2::new((p.x - start.x) / extent.x, (p.y - start.y) / extent.y);
                    if !(0.0..1.0).contains(&q.x) || !(0.0..1.0).contains(&q.y) {
                        continue;
                    }
                    let sx = (q.x * w as f32) as usize;
                    let sy = (q.y * h as f32) as usize;
                    let a = map.as_slice()
                        [2 * ((v + sy.min(h - 1)) * stride + u + sx.min(w - 1)) + 1]
                        as f32
                        / 255.;
                    let k = (y * size.x as usize + x) * 4;
                    composite_pixel(&mut pixels[k..k + 4], rgb, a * cmd.rgba[3]);
                }
            }
        }
        result
    }
}

#[godot_api(secondary)]
impl PaintDocument {
    #[func]
    fn artwork_text(
        size: Vector2i,
        transform: Transform2D,
        clip: Rect2,
        text: GString,
        font: Gd<godot::classes::Font>,
        px: i32,
        leading: f32,
        alignment: i32,
        color: Color,
    ) -> PackedByteArray {
        use godot::classes::{
            TextParagraph, TextServerManager, image::Format, text_server::LineBreakFlag as Break,
        };
        let Some(ts) = TextServerManager::singleton().get_primary_interface() else {
            return PackedByteArray::new();
        };
        let mut paragraph = TextParagraph::new_gd();
        paragraph.set_width(clip.size.x.max(1.));
        paragraph.set_break_flags(Break::MANDATORY | Break::WORD_BOUND | Break::ADAPTIVE);
        paragraph.add_string(&text, &font, px.clamp(1, 512));
        let mut atlases = Vec::new();
        let mut commands = Vec::new();
        let mut y = clip.position.y;
        let scale = transform.a.length().max(transform.b.length()).clamp(1., 8.);
        for line in 0..paragraph.get_line_count() {
            if y >= clip.position.y + clip.size.y {
                break;
            }
            let mut x = clip.position.x
                + (clip.size.x - paragraph.get_line_width(line))
                    * match alignment {
                        1 => 0.5,
                        2 => 1.,
                        _ => 0.,
                    };
            let baseline = y + paragraph.get_line_ascent(line);
            let glyphs = ts.shaped_text_get_glyphs(paragraph.get_line_rid(line));
            for g in glyphs.iter_shared() {
                let rid = g.at("font_rid").to::<Rid>();
                let index = g.at("index").to::<i64>();
                let height = g.at("font_size").to::<i32>().max(1);
                let sz = Vector2i::new(((height as f32 * scale).round() as i32).clamp(1, 1024), 0);
                let ratio = height as f32 / sz.x as f32;
                let offset = g.at("offset").to::<Vector2>();
                let advance = g.at("advance").to::<f32>();
                let repeat = g.at("repeat").to::<i32>();
                if !rid.is_valid() {
                    x += advance * repeat as f32;
                    continue;
                }
                let extent = ts.font_get_glyph_size(rid, sz, index) * ratio;
                let uv = ts.font_get_glyph_uv_rect(rid, sz, index);
                let origin = ts.font_get_glyph_offset(rid, sz, index) * ratio + offset;
                let idx = ts.font_get_glyph_texture_idx(rid, sz, index);
                if idx < 0 || extent.x <= 0. || extent.y <= 0. {
                    x += advance * repeat as f32;
                    continue;
                }
                let key = (rid, sz, idx);
                let atlas = atlases.iter().position(|k| *k == key).unwrap_or_else(|| {
                    atlases.push(key);
                    atlases.len() - 1
                });
                for _ in 0..repeat {
                    commands.push(TextCommand {
                        atlas,
                        stride: 0,
                        uv: [
                            uv.position.x as usize,
                            uv.position.y as usize,
                            uv.size.x as usize,
                            uv.size.y as usize,
                        ],
                        position: [x + origin.x, baseline + origin.y],
                        extent: [extent.x, extent.y],
                        rgba: [color.r, color.g, color.b, color.a],
                    });
                    x += advance;
                }
            }
            y += (paragraph.get_line_size(line).y + leading).max(1.);
        }
        // Fetch each atlas only after all glyph requests have populated it.
        let mut maps = Vec::with_capacity(atlases.len());
        for (i, (rid, sz, idx)) in atlases.into_iter().enumerate() {
            let Some(mut img) = ts.font_get_texture_image(rid, sz, idx) else {
                return PackedByteArray::new();
            };
            if img.get_format() != Format::LA8 {
                img = img.duplicate_resource();
                img.convert(Format::LA8);
            }
            for cmd in &mut commands {
                if cmd.atlas == i {
                    cmd.stride = img.get_width() as usize;
                }
            }
            maps.push(img.get_data());
        }
        Self::draw_text_native(size, transform, clip, &maps, &commands)
    }
}
