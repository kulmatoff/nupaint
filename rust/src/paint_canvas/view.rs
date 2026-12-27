use super::*;

impl PaintCanvas {
    pub(super) fn timeline_height(&self) -> f32 {
        self.base()
            .get_meta_ex("timeline_height")
            .default(&0f32.to_variant())
            .done()
            .to::<f32>()
    }

    pub(crate) fn set_right_inset(&mut self, width: f32) {
        self.right_inset = width;
        self.resize_canvas();
    }

    pub(super) fn fitted_scale(&self) -> f32 {
        let size = self.base().get_size();

        let available = Vector2::new(
            (size.x - 24.0 - FIT_TOOLS_INSET - self.right_inset).max(1.0),
            // Leave the top edge reachable below the floating project bar.
            (size.y - 88.0).max(1.0),
        );

        (available.x / self.width as f32).min(available.y / self.height as f32)
    }

    pub(super) fn resize_canvas(&mut self) {
        let size = self.base().get_size();

        self.previous_size = size;

        if self.fit_view {
            self.view_scale = self.fitted_scale() / if self.repeats != 0 { 3. } else { 1. };
            self.view_offset = Vector2::new((FIT_TOOLS_INSET - self.right_inset) * 0.5, 0.0);
        }

        use godot::classes::canvas_item::TextureFilter;
        // Fractional magnification repeats entire rows and columns with nearest
        // sampling. Keep 1:1 and pixel-level zoom sharp.
        let filter = if self.view_scale == 1.0 || self.view_scale >= 2.0 {
            TextureFilter::NEAREST
        } else if self.view_scale > 1.0 {
            TextureFilter::LINEAR
        } else {
            TextureFilter::LINEAR_WITH_MIPMAPS
        };
        self.base_mut().set_texture_filter(filter);

        let display_size = Vector2::new(
            self.width as f32 * self.view_scale,
            self.height as f32 * self.view_scale,
        );

        self.canvas_rect = Rect2::new((size - display_size) * 0.5 + self.view_offset, display_size);

        self.base_mut().queue_redraw();
    }

    pub(super) fn zoom_at(&mut self, anchor: Vector2, factor: f32) {
        let old_scale = self.view_scale;

        let new_scale = (old_scale * factor).clamp(0.02, 32.0);

        if (new_scale - old_scale).abs() < 0.000001 {
            return;
        }

        let image_point = (anchor - self.canvas_rect.position) / old_scale;

        self.fit_view = false;
        self.view_scale = new_scale;

        let size = self.base().get_size();

        let display_size = Vector2::new(
            self.width as f32 * new_scale,
            self.height as f32 * new_scale,
        );

        let centered = (size - display_size) * 0.5;

        self.view_offset = anchor - image_point * new_scale - centered;

        self.resize_canvas();
    }

    pub(crate) fn view(&self) -> (bool, f32, Vector2) {
        let mut offset = self.view_offset;
        if self.mirrored {
            offset.x = FIT_TOOLS_INSET - self.right_inset - offset.x;
        }
        (self.fit_view, self.view_scale, offset)
    }

    pub(crate) fn restore_view(&mut self, view: (bool, f32, Vector2)) {
        (self.fit_view, self.view_scale, self.view_offset) = view;
        if self.mirrored {
            self.view_offset.x = FIT_TOOLS_INSET - self.right_inset - self.view_offset.x;
        }
        self.resize_canvas();
    }

    pub fn fit_canvas(&mut self) {
        self.finish_interaction();

        self.fit_view = true;
        self.view_offset = Vector2::ZERO;

        self.resize_canvas();
    }

    pub fn set_canvas_zoom(&mut self, scale: f32) {
        self.finish_interaction();

        self.fit_view = false;
        self.view_scale = scale.clamp(0.02, 32.0);
        self.view_offset = Vector2::ZERO;

        self.resize_canvas();
    }

    pub fn zoom_canvas_step(&mut self, direction: f32) {
        self.finish_interaction();

        let center = self.base().get_size() * 0.5;

        self.zoom_at(center, 1.25_f32.powf(direction));
    }

    pub(crate) fn mirror(&mut self) {
        // Reflect the canvas center across the unobstructed viewport center.
        self.view_offset.x = FIT_TOOLS_INSET - self.right_inset - self.view_offset.x;
        self.mirrored = !self.mirrored;
        self.resize_canvas();
    }
    fn reflect(&self, p: Vector2) -> Vector2 {
        if self.mirrored {
            Vector2::new(self.width as f32 - p.x, p.y)
        } else {
            p
        }
    }
    pub(super) fn image_position(&self, p: Vector2) -> Vector2 {
        let local = p - self.canvas_rect.position;

        self.reflect(Vector2::new(
            local.x / self.canvas_rect.size.x * self.width as f32,
            local.y / self.canvas_rect.size.y * self.height as f32,
        ))
    }

    pub(super) fn screen_position(&self, p: Vector2) -> Vector2 {
        let p = self.reflect(p);
        self.canvas_rect.position
            + Vector2::new(
                p.x / self.width as f32 * self.canvas_rect.size.x,
                p.y / self.height as f32 * self.canvas_rect.size.y,
            )
    }
}
