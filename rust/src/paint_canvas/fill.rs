use super::*;

impl PaintCanvas {
    pub(super) fn fill(&mut self, position: Vector2, erase: bool) {
        self.commit_tolerance();

        if !self.mask_paint && !self.document.bind().active_visible() {
            return;
        }

        let p = self.paint_point(position);

        let x = (p.x as i32).clamp(0, self.width - 1);
        let y = (p.y as i32).clamp(0, self.height - 1);

        let original = self.edit_rows();

        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;

        let color = self.brush_color;

        let replacement = if erase {
            [0; 4]
        } else {
            [byte(color.r), byte(color.g), byte(color.b), byte(color.a)]
        };

        if self.has_selection() && self.selection.mask[(y * self.width + x) as usize] == 0 {
            return;
        }
        let Some(mut preview) = FillPreview::new(original, x as usize, y as usize, replacement)
        else {
            return;
        };

        self.document.bind_mut().begin_action();
        if !self.selection.full {
            preview.restrict(self.selection.mask.clone());
        }
        preview.axis = self.axis;
        self.show_tolerance(position, tolerance::Preview::Fill(preview));
    }
}
