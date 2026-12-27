use super::*;

impl PaintCanvas {
    pub(super) fn navigator(&self) -> Option<Navigator> {
        let size = self.base().get_size();
        let mut nav = Navigator::new(self.canvas_rect, size)?;
        let bottom = self.timeline_height();
        if bottom > 0. {
            let shift = Vector2::new(0., bottom);
            nav.preview.position -= shift;
            if nav.preview.position.y < 428. {
                return None;
            }
            if let Some(view) = &mut nav.visible {
                view.position -= shift;
            }
        }
        Some(nav)
    }
    pub(super) fn navigate(&mut self, nav: &Navigator, position: Vector2) {
        self.fit_view = false;
        self.view_offset = nav.offset(position - self.navigator_grab, self.base().get_size());
        self.resize_canvas();
    }

    pub(super) fn draw_navigator(&mut self, nav: &Navigator) {
        let frame = nav.preview.grow(5.0);
        self.base_mut()
            .draw_rect(frame.grow(1.0), Color::from_rgba(0.5, 0.5, 0.5, 0.8));
        self.base_mut()
            .draw_rect(frame, Color::from_rgba(0.12, 0.12, 0.12, 1.0));
        if let Some(checker) = self.checker.clone() {
            self.base_mut()
                .draw_texture_rect(&checker, nav.preview, true);
        }
        self.draw_tiles(nav.preview, self.view_scale * nav.ratio);
        if let Some(rect) = nav.visible {
            let accent = Color::from_rgba(0.22, 0.82, 1.0, 1.0);
            self.base_mut()
                .draw_rect_ex(rect, BLACK)
                .filled(false)
                .width(3.0)
                .done();
            self.base_mut()
                .draw_rect_ex(rect, accent)
                .filled(false)
                .width(1.5)
                .done();
        }
    }
}

pub(super) struct Navigator {
    pub(super) preview: Rect2,
    pub(super) visible: Option<Rect2>,
    ratio: f32,
}

impl Navigator {
    pub(super) fn new(canvas: Rect2, size: Vector2) -> Option<Self> {
        let viewport = Rect2::new(Vector2::ZERO, size);
        if viewport.encloses(canvas) || canvas.size.x <= 0.0 || canvas.size.y <= 0.0 {
            return None;
        }
        // Keep clear of the floating tools even in short windows.
        let height = 120.0_f32.min(size.y - 444.0);
        if height < 32.0 || size.x < 100.0 {
            return None;
        }
        let ratio = ((size.x * 0.32).min(168.0) / canvas.size.x).min(height / canvas.size.y);
        let extent = canvas.size * ratio;
        let origin = Vector2::new(14.0, size.y - 14.0 - extent.y);
        let preview = Rect2::new(origin, extent);
        let visible = viewport.intersect(canvas).map(|part| {
            Rect2::new(
                origin + (part.position - canvas.position) * ratio,
                part.size * ratio,
            )
        });
        Some(Self {
            preview,
            visible,
            ratio,
        })
    }

    fn offset(&self, center: Vector2, size: Vector2) -> Vector2 {
        let offset = (self.preview.center() - center) / self.ratio;
        let limit = (self.preview.size / self.ratio - size) * 0.5;
        let x = limit.x.max(0.0);
        let y = limit.y.max(0.0);
        Vector2::new(offset.x.clamp(-x, x), offset.y.clamp(-y, y))
    }
}

#[cfg(test)]
mod navigator_tests {
    use super::*;

    #[test]
    fn fitted_artwork_needs_no_navigator() {
        let size = Vector2::new(800.0, 600.0);
        assert!(Navigator::new(Rect2::new(Vector2::ZERO, size), size).is_none());
    }

    #[test]
    fn navigator_maps_viewport_and_clamps_drag() {
        let size = Vector2::new(800.0, 600.0);
        let canvas = Rect2::new(-size * 0.5, size * 2.0);
        let nav = Navigator::new(canvas, size).unwrap();
        let visible = nav.visible.unwrap();
        assert_eq!(visible.size, nav.preview.size * 0.5);
        assert_eq!(visible.center(), nav.preview.center());
        assert_eq!(nav.offset(visible.center(), size), Vector2::ZERO);
        assert_eq!(nav.offset(nav.preview.end(), size), -size * 0.5);
        assert_eq!(nav.offset(Vector2::ZERO, size), size * 0.5);
    }

    #[test]
    fn portrait_view_clips_to_artwork() {
        let size = Vector2::new(800.0, 600.0);
        let canvas = Rect2::new(Vector2::new(200.0, 0.0), Vector2::new(400.0, 1200.0));
        let nav = Navigator::new(canvas, size).unwrap();
        assert_eq!(nav.visible.unwrap().size, Vector2::new(40.0, 60.0));
        assert_eq!(
            nav.offset(nav.preview.end(), size),
            Vector2::new(0.0, -300.0)
        );
    }
}
