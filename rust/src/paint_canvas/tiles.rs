use super::*;

impl PaintCanvas {
    pub(crate) fn invalidate_all(&mut self) {
        self.dirty_tiles.fill(true);
    }

    pub(super) fn invalidate_region(&mut self, rect: Rect2i) {
        if self.document.bind().edit_requires_full_frame() {
            self.invalidate_all();
            return;
        }
        let margin = self.document.bind().effect_margin();
        let rect = rect.grow(margin);
        let x0 = rect.position.x.clamp(0, self.width);
        let y0 = rect.position.y.clamp(0, self.height);

        let x1 = (rect.position.x + rect.size.x).clamp(0, self.width);

        let y1 = (rect.position.y + rect.size.y).clamp(0, self.height);

        if x0 >= x1 || y0 >= y1 {
            return;
        }

        let first_col = x0 / TILE;
        let first_row = y0 / TILE;

        let last_col = (x1 - 1) / TILE;
        let last_row = (y1 - 1) / TILE;

        for row in first_row..=last_row {
            for col in first_col..=last_col {
                let index = (row * self.cols + col) as usize;

                self.dirty_tiles[index] = true;
            }
        }
    }

    pub(super) fn update_tiles(&mut self) {
        if !self.mask_solo && self.dirty_tiles.iter().all(|&dirty| dirty) {
            let solid = self.document.bind().solid_composite();
            if let Some(color) = solid {
                self.textures.fill(Some(Tile::Solid(color)));
                self.dirty_tiles.fill(false);
                self.base_mut().queue_redraw();
                return;
            }
        }
        if !self.dirty_tiles.iter().any(|&b| b) {
            return;
        }
        let frame = if !self.mask_solo
            && self.dirty_tiles.iter().all(|&dirty| dirty)
            && self.document.bind().full_pass()
        {
            Some(self.document.bind().canvas_region(
                Rect2i::from_components(0, 0, self.width, self.height),
                self.perspective_preview,
            ))
        } else {
            None
        };
        let mut changed = false;

        for index in 0..(self.cols * self.rows) as usize {
            if !self.dirty_tiles[index] {
                continue;
            }

            let col = index as i32 % self.cols;
            let row = index as i32 / self.cols;

            let rect = Rect2i::new(
                Vector2i::new(col * TILE, row * TILE),
                Vector2i::new(
                    TILE.min(self.width - col * TILE),
                    TILE.min(self.height - row * TILE),
                ),
            );

            let pixels = if self.mask_solo {
                self.document.bind().mask_region(rect)
            } else if let Some(frame) = &frame {
                let mut block = PackedByteArray::new();
                let stride = rect.size.x as usize * 4;
                block.resize(stride * rect.size.y as usize);
                for (dy, line) in block.as_mut_slice().chunks_exact_mut(stride).enumerate() {
                    let offset = ((rect.position.y as usize + dy) * self.width as usize
                        + rect.position.x as usize)
                        * 4;
                    line.copy_from_slice(&frame.as_slice()[offset..offset + stride]);
                }
                block
            } else {
                self.document
                    .bind()
                    .canvas_region(rect, self.perspective_preview)
            };

            let Some(mut image) =
                Image::create_from_data(rect.size.x, rect.size.y, false, Format::RGBA8, &pixels)
            else {
                continue;
            };

            // Keep the mip chain on every dirty tile, even while zoomed in.
            // Changing zoom then only switches filtering, without re-uploading.
            let error = image.generate_mipmaps();
            if error != Error::OK {
                godot_warn!("Using full-resolution tile {index} after mipmap error: {error:?}");
            }

            if let Some(Tile::Texture(texture)) = self.textures[index].as_mut()
                && texture.has_mipmaps() == image.has_mipmaps()
            {
                texture.update(&image);
            } else {
                self.textures[index] = ImageTexture::create_from_image(&image).map(Tile::Texture);
            }

            self.dirty_tiles[index] = false;

            changed = true;
        }

        if changed {
            self.base_mut().queue_redraw();
        }
    }

    pub(super) fn draw_checkerboard(&mut self, area: Rect2) {
        if !self.pixel_art {
            if let Some(texture) = self.checker.clone() {
                self.base_mut().draw_texture_rect(&texture, area, true);
            }
            return;
        }

        let cell = 16.0 * self.view_scale;
        let viewport = self.base().get_size();
        let start = area.position;
        let end = start + area.size;

        let left = start.x.max(0.0);
        let top = start.y.max(0.0);
        let right = end.x.min(viewport.x);
        let bottom = end.y.min(viewport.y);

        if left >= right || top >= bottom {
            return;
        }

        let x0 = ((left - start.x) / cell).floor() as i32;
        let y0 = ((top - start.y) / cell).floor() as i32;
        let x1 = ((right - start.x) / cell).ceil() as i32;
        let y1 = ((bottom - start.y) / cell).ceil() as i32;

        let light = Color::from_rgba(235.0 / 255.0, 235.0 / 255.0, 235.0 / 255.0, 1.0);
        let dark = Color::from_rgba(179.0 / 255.0, 179.0 / 255.0, 179.0 / 255.0, 1.0);

        self.base_mut().draw_rect(area, light);

        for y in y0..y1 {
            for x in x0..x1 {
                if (x + y) % 2 == 0 {
                    continue;
                }

                let px = start.x + x as f32 * cell;
                let py = start.y + y as f32 * cell;

                let rect = Rect2::new(
                    Vector2::new(px, py),
                    Vector2::new(cell.min(end.x - px), cell.min(end.y - py)),
                );

                self.base_mut().draw_rect(rect, dark);
            }
        }
    }

    pub(super) fn draw_transparency_grid(&mut self) {
        if self.checker.is_none() {
            let mut bytes = Vec::with_capacity(24 * 24 * 4);
            for y in 0..24 {
                for x in 0..24 {
                    let gray = if (x / 12 + y / 12) % 2 == 0 { 235 } else { 179 };
                    bytes.extend_from_slice(&[gray, gray, gray, 255]);
                }
            }
            let data = PackedByteArray::from(bytes.as_slice());
            self.checker = Image::create_from_data(24, 24, false, Format::RGBA8, &data)
                .and_then(|image| ImageTexture::create_from_image(&image));
        }

        self.draw_checkerboard(self.canvas_rect);
    }

    pub(super) fn draw_pixel_grid(&mut self) {
        let scale = self.view_scale;
        let origin = self.canvas_rect.position;
        let viewport = self.base().get_size();
        let left = origin.x.max(0.0);
        let top = origin.y.max(0.0);
        let right = (origin.x + self.canvas_rect.size.x).min(viewport.x);
        let bottom = (origin.y + self.canvas_rect.size.y).min(viewport.y);
        if left >= right || top >= bottom {
            return;
        }

        let color = Color::from_rgba(0.5, 0.5, 0.5, 0.55);
        for i in
            ((left - origin.x) / scale).ceil() as i32..=((right - origin.x) / scale).floor() as i32
        {
            if i % self.grid.x.max(1) != 0 {
                continue;
            }
            let x = (origin.x + i as f32 * scale).round() + 0.5;
            self.base_mut()
                .draw_line(Vector2::new(x, top), Vector2::new(x, bottom), color);
        }
        for i in
            ((top - origin.y) / scale).ceil() as i32..=((bottom - origin.y) / scale).floor() as i32
        {
            if i % self.grid.y.max(1) != 0 {
                continue;
            }
            let y = (origin.y + i as f32 * scale).round() + 0.5;
            self.base_mut()
                .draw_line(Vector2::new(left, y), Vector2::new(right, y), color);
        }
    }

    pub(super) fn draw_tiles(&mut self, canvas: Rect2, scale: f32) {
        if let Some(Some(Tile::Solid(color))) = self.textures.first() {
            let color = *color;
            if self
                .textures
                .iter()
                .all(|t| matches!(t, Some(Tile::Solid(c)) if *c == color))
            {
                self.base_mut().draw_rect(canvas, color);
                return;
            }
        }

        let viewport = self.base().get_size();

        for index in 0..self.textures.len() {
            let Some(texture) = self.textures[index].clone() else {
                continue;
            };

            let col = index as i32 % self.cols;
            let row = index as i32 / self.cols;

            let x = col * TILE;
            let y = row * TILE;

            let width = TILE.min(self.width - x);
            let height = TILE.min(self.height - y);

            let left = if self.mirrored {
                self.width - x - width
            } else {
                x
            };
            let position = canvas.position + Vector2::new(left as f32 * scale, y as f32 * scale);

            let size = Vector2::new(width as f32 * scale, height as f32 * scale);

            // Skip tiles outside the visible viewport.
            if position.x + size.x <= 0.0
                || position.y + size.y <= 0.0
                || position.x >= viewport.x
                || position.y >= viewport.y
            {
                continue;
            }

            let rect = Rect2::new(position, size);
            match texture {
                Tile::Solid(color) => self.base_mut().draw_rect(rect, color),
                Tile::Texture(image) => {
                    let mut rect = rect;
                    if self.mirrored {
                        rect.size.x *= -1.;
                    }
                    self.base_mut().draw_texture_rect(&image, rect, false)
                }
            }
        }
    }
}
