use super::*;

#[godot_api(secondary)]
impl PaintCanvas {
    #[func]
    fn transforming(&self) -> bool {
        self.transform.is_some()
    }
    #[func]
    pub(crate) fn mask_painting(&mut self, on: bool) {
        self.edit_mask(on, false);
    }
    #[func]
    pub(crate) fn edit_mask(&mut self, on: bool, solo: bool) {
        self.finish_interaction();
        self.mask_paint = on;
        self.mask_index = self.document.bind().selected_layer();
        self.mask_solo = on && solo;
        self.sync_surface();
        self.invalidate_all();
    }
    #[func]
    fn mask_mode(&self) -> i32 {
        if self.mask_solo {
            2
        } else {
            self.mask_paint as i32
        }
    }
    pub(super) fn edit_rows(&self) -> crate::fill_preview::Rows {
        let d = self.document.bind();
        if self.mask_paint {
            d.mask_surface()
        } else {
            d.active_rows()
        }
    }

    #[func]
    fn grid_options(&mut self, grid: Vector2i, pixel: bool) {
        self.grid = grid;
        self.pixel_art = pixel;
        self.base_mut().queue_redraw();
    }
    #[func]
    fn brush_options(&mut self, pencil: bool, smoothing: f32) {
        self.pencil = pencil;
        self.smoothing = smoothing.clamp(0., 0.95);
    }
    #[func]
    fn select_layer_mask(&mut self) {
        self.finish_interaction();
        // Selection tools use a binary mask, so select at half coverage.
        let values = self.document.bind().mask_pixels();
        self.set_selection(std::sync::Arc::new(
            values
                .as_slice()
                .iter()
                .map(|&v| u8::from(v >= 128))
                .collect(),
        ));
    }
    #[func]
    fn create_layer_mask(&mut self, invert: bool) {
        self.finish_interaction();
        let mut doc = self.document.bind_mut();
        let mut mask = if self.selection.mask.is_empty() {
            vec![255; (self.width * self.height) as usize]
        } else {
            self.selection.mask.iter().map(|&v| v * 255).collect()
        };
        if invert {
            for a in &mut mask {
                *a = 255 - *a;
            }
        }
        doc.set_mask(mask.as_slice().into());
        doc.selection_mask = Default::default();
        drop(doc);
        self.reload_document();
    }
    #[func]
    fn selection_alpha(&self) -> PackedByteArray {
        PackedByteArray::from(
            self.selection
                .mask
                .iter()
                .map(|v| v * 255)
                .collect::<Vec<_>>()
                .as_slice(),
        )
    }
    #[func]
    fn image_point(&self, p: Vector2) -> Vector2 {
        self.image_position(p)
    }
    #[func]
    fn screen_point(&self, p: Vector2) -> Vector2 {
        self.screen_position(p)
    }
    #[func]
    pub fn new_document(&mut self, width: i32, height: i32, white: bool) {
        self.finish_interaction();

        self.width = width.clamp(1, crate::MAX_DIMENSION);
        self.height = height.clamp(1, crate::MAX_DIMENSION);

        self.cols = (self.width + TILE - 1) / TILE;
        self.rows = (self.height + TILE - 1) / TILE;

        let count = (self.cols * self.rows) as usize;

        self.textures = vec![None; count];
        self.dirty_tiles = vec![true; count];

        self.document
            .bind_mut()
            .initialize_size(self.width, self.height, white);

        self.surface.bind_mut().initialize(self.width, self.height);

        self.mask_paint = false;
        self.mask_solo = false;
        if self.base().has_meta("artwork_color") {
            self.base_mut().remove_meta("artwork_color");
        }
        self.interaction = Interaction::None;
        self.lasso.clear();
        self.selection = Selection::default();
        self.axis = None;
        self.guide_drag = 0;
        self.repeats = 0;

        self.fit_view = true;
        self.view_offset = Vector2::ZERO;

        self.reload_document();
        self.resize_canvas();
        self.update_tiles();

        self.emit_document_changed();
    }

    #[func]
    pub fn reload_document(&mut self) {
        if !self.initialized {
            return;
        }

        let (w, h) = {
            let d = self.document.bind();
            (d.document_width(), d.document_height())
        };
        if (w, h) != (self.width, self.height) {
            self.width = w;
            self.height = h;
            self.cols = w.div_euclid(TILE) + i32::from(w % TILE != 0);
            self.rows = (h + TILE - 1) / TILE;
            let n = (self.cols * self.rows) as usize;
            self.textures = vec![None; n];
            self.dirty_tiles = vec![true; n];
            self.surface.bind_mut().initialize(w, h);
            self.selection = Selection::default();
            self.axis = None;
            self.resize_canvas();
        }
        let mask = self.document.bind().selection_mask.clone();
        if !std::sync::Arc::ptr_eq(&mask, &self.selection.mask) && self.tolerance.is_none() {
            self.display_selection(mask);
        }
        if self.mask_paint {
            let d = self.document.bind();
            if d.selected_layer() != self.mask_index || d.mask_flags(self.mask_index as usize) == 0
            {
                self.mask_paint = false;
                self.mask_solo = false;
            }
        }
        let rows = self.edit_rows();
        self.surface.bind_mut().set_rows(&rows);

        self.invalidate_all();
    }

    #[func]
    pub fn finish_interaction(&mut self) {
        if !self.initialized {
            return;
        }

        self.commit_transform();
        self.commit_tolerance();

        let interaction = self.interaction;

        self.interaction = Interaction::None;

        match interaction {
            Interaction::Gradient => {
                let a = self.paint_point(self.zoom_anchor);
                let b = self.paint_point(self.mouse_position);
                self.document.bind_mut().paint_gradient(
                    self.gradient_data.as_slice(),
                    a,
                    b,
                    &self.selection.mask,
                    self.mask_paint,
                );
                self.reload_document();
                self.emit_document_changed();
            }
            Interaction::Select => self.apply_selection(),
            Interaction::Warp => {
                self.document.bind_mut().commit_action();
                self.sync_surface();
                self.emit_document_changed();
            }
            Interaction::Paint => {
                self.surface.bind_mut().end_stroke();

                self.sync_stroke();
                if self.has_selection() || self.mask_paint {
                    self.sync_surface();
                }

                self.document.bind_mut().commit_action();

                self.emit_document_changed();
            }

            Interaction::Lasso => {
                if self.lasso.len() >= 3 {
                    let points = PackedVector2Array::from(self.lasso.as_slice());

                    self.document.bind_mut().begin_action();

                    self.surface
                        .bind_mut()
                        .fill_polygon(points, self.brush_color);

                    if let Some(a) = self.axis {
                        let mirror: Vec<_> = self.lasso.iter().map(|&p| a.reflect(p)).collect();
                        self.surface.bind_mut().fill_polygon(
                            PackedVector2Array::from(mirror.as_slice()),
                            self.brush_color,
                        );
                    }
                    self.commit_surface();

                    self.emit_document_changed();
                }

                self.lasso.clear();
            }

            _ => {}
        }

        self.base_mut().queue_redraw();
    }

    #[func]
    pub fn cancel_lasso(&mut self) {
        if self.interaction == Interaction::Lasso {
            self.interaction = Interaction::None;
            self.lasso.clear();

            self.base_mut().queue_redraw();
        }
    }

    #[func]
    pub fn undo(&mut self) {
        if self.cancel_transform() || self.cancel_fill_preview() {
            return;
        }

        self.finish_interaction();

        let changed = self.document.bind_mut().undo();

        if changed {
            self.reload_document();
            self.emit_document_changed();
        }
    }

    #[func]
    pub fn redo(&mut self) {
        if self.cancel_transform() || self.cancel_fill_preview() {
            return;
        }

        self.finish_interaction();

        let changed = self.document.bind_mut().redo();

        if changed {
            self.reload_document();
            self.emit_document_changed();
        }
    }

    #[func]
    pub fn clear_layer(&mut self) {
        self.finish_interaction();
        if self.mask_paint {
            self.document
                .bind_mut()
                .clear_mask_pixels(&self.selection.mask);
            self.reload_document();
            self.emit_document_changed();
            return;
        }
        if !self.document.bind().active_visible() {
            return;
        }

        self.document.bind_mut().clear_pixels(&self.selection.mask);
        self.reload_document();

        self.emit_document_changed();
    }

    #[func]
    pub fn save_png(&mut self, path: GString) -> Error {
        self.finish_interaction();

        let pixels = self.document.bind().flatten();

        let Some(image) =
            Image::create_from_data(self.width, self.height, false, Format::RGBA8, &pixels)
        else {
            return Error::FAILED;
        };

        image.save_png(&path)
    }

    #[func]
    pub fn stroke_statistics(&self) -> GString {
        self.surface.bind().stroke_statistics()
    }
}

#[godot_api(secondary)]
impl PaintCanvas {
    #[func]
    fn reset_pack_tips(&mut self) -> i32 {
        if matches!(self.tip, crate::stroke::Tip::Custom(..)) {
            self.tip = Default::default();
        }
        self.pack_tips.clear();
        crate::stroke::TIPS.len() as i32
    }
    #[func]
    fn add_pack_tip(&mut self, source: GString) -> PackedByteArray {
        let Some(tip) = crate::stroke::Tip::from_pack(&source.to_string()) else {
            return PackedByteArray::new();
        };
        let bytes = tip.preview();
        self.pack_tips.push(tip);
        bytes.as_slice().into()
    }
}
