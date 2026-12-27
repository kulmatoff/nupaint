use super::*;

impl PaintCanvas {
    pub(super) fn small_pixel_pencil(&self) -> bool {
        self.pixel_art && self.pencil && self.tool == BRUSH && self.brush_size < 64.0
    }

    pub(super) fn pencil_point(&self, p: Vector2) -> Vector2 {
        if self.small_pixel_pencil() {
            Vector2::new(p.x.floor() + 0.5, p.y.floor() + 0.5)
        } else {
            p
        }
    }
    pub(super) fn paint_point(&self, position: Vector2) -> Vector2 {
        let p = self.image_position(position);
        if self.mask_paint {
            p
        } else {
            if self.perspective_preview {
                self.document.bind().local_point(p)
            } else {
                self.document.bind().affine_point(p)
            }
        }
    }
    pub(super) fn begin_stroke(&mut self, position: Vector2) {
        if self.mask_paint {
            let rows = self.document.bind().mask_surface();
            self.surface.bind_mut().set_rows(&rows);
        } else if !self.document.bind().active_visible() {
            return;
        }
        self.document.bind_mut().begin_action();
        if !self.mask_paint
            && self.perspective_preview
            && self.document.bind_mut().prepare_raster_paint()
        {
            self.sync_surface();
            self.invalidate_all();
        }
        let point = self.pencil_point(self.paint_point(position));
        let erase = self.tool == ERASER;
        self.interaction = Interaction::Paint;

        self.filtered = point;
        self.ink_time = std::time::Instant::now();
        self.ink_speed = 0.;
        self.surface.bind_mut().use_axis(self.axis);
        self.surface.bind_mut().brush_options(
            self.repeats != 0,
            self.pencil && matches!(self.tool, BRUSH | ERASER),
            if self.tool == BRUSH && !self.pencil {
                self.tip.clone()
            } else {
                Default::default()
            },
            self.ink_min,
        );
        self.surface.bind_mut().begin_tool_stroke(
            point,
            self.brush_size,
            self.brush_softness,
            self.brush_color,
            erase,
            self.tool == BRUSH,
            match self.tool {
                BLUR if !erase => Some(crate::stroke::Effect::Blur),
                SMEAR if !erase => Some(crate::stroke::Effect::Smear),
                _ => None,
            },
        );
    }

    pub(super) fn sync_stroke(&mut self) {
        let rect = self.surface.bind_mut().take_dirty_rect();

        if rect.size.x <= 0 || rect.size.y <= 0 {
            return;
        }

        let pixels = self.surface.bind_mut().get_region(rect);

        if self.mask_paint {
            self.document
                .bind_mut()
                .write_mask(rect, pixels, &self.selection.mask);
        } else {
            self.document
                .bind_mut()
                .write_region(rect, pixels, &self.selection.mask);
        }

        self.invalidate_region(rect);
    }

    pub(super) fn sync_surface(&mut self) {
        let rows = self.edit_rows();
        self.surface.bind_mut().set_rows(&rows);
    }

    pub(super) fn commit_surface(&mut self) {
        let pixels = self.surface.bind_mut().get_pixels();

        {
            let mut document = self.document.bind_mut();

            if self.mask_paint {
                document.write_mask(
                    Rect2i::from_components(0, 0, self.width, self.height),
                    pixels,
                    &self.selection.mask,
                );
            } else if !self.selection.mask.is_empty() {
                let rect = Rect2i::new(Vector2i::ZERO, Vector2i::new(self.width, self.height));
                document.write_region(rect, pixels, &self.selection.mask);
            } else {
                document.set_layer_pixels(pixels);
            }
            document.commit_action();
        }

        if self.has_selection() {
            self.sync_surface();
        }
        self.invalidate_all();
    }

    pub(super) fn pick(&mut self, position: Vector2) {
        let color = self.sample_color(position);
        if color.a == 0. {
            return;
        }
        self.brush_color = color;

        self.base_mut().call_deferred(
            "emit_signal",
            &[
                StringName::from("color_picked").to_variant(),
                color.to_variant(),
            ],
        );
    }
}

#[godot_api(secondary)]
impl PaintCanvas {
    #[func]
    fn sample_color(&self, position: Vector2) -> Color {
        if !self.canvas_rect.contains_point(position) {
            return Color::TRANSPARENT_BLACK;
        }

        let p = self.image_position(position);

        let x = (p.x as i32).clamp(0, self.width - 1);
        let y = (p.y as i32).clamp(0, self.height - 1);

        let rect = Rect2i::new(Vector2i::new(x, y), Vector2i::new(1, 1));

        let pixels = if self.mask_paint {
            self.document.bind().mask_region(rect)
        } else {
            self.document.bind().flatten_region(rect)
        };

        let bytes = pixels.as_slice();

        if bytes.len() != 4 || bytes[3] == 0 {
            return Color::TRANSPARENT_BLACK;
        }

        Color::from_rgba(
            bytes[0] as f32 / 255.0,
            bytes[1] as f32 / 255.0,
            bytes[2] as f32 / 255.0,
            1.0,
        )
    }
}
