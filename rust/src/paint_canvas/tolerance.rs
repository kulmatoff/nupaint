use super::loupe::{Sample, rgba};
use super::similar::Similar;
use super::*;
use godot::classes::{Button, ColorRect, PackedScene, PopupPanel};

pub(super) enum Preview {
    Fill(FillPreview),
    Similar(Similar),
    Connected(Connected),
}
pub(super) struct Tolerance {
    field: Gd<DragField>,
    color: Gd<Button>,
    chip: Gd<ColorRect>,
    popup: Gd<PopupPanel>,
    pub sample: Sample,
    preview: Preview,
}
impl Tolerance {
    pub fn target(&self) -> [u8; 4] {
        let c = self.chip.get_color();
        [c.r, c.g, c.b, c.a].map(|v| (v.clamp(0., 1.) * 255.).round() as u8)
    }
    fn close(mut self) {
        self.field.bind_mut().cancel_editing();
        self.field.hide();
        self.color.hide();
        self.field.queue_free();
        self.color.queue_free();
    }
}

impl PaintCanvas {
    pub(super) fn start_similar(&mut self, position: Vector2, mode: u8) {
        self.commit_tolerance();
        let rows = self.edit_rows();
        let mut preview = Similar::new(rows, self.selection.mask.clone(), mode);
        preview.axis = self.axis;
        self.show_tolerance(position, Preview::Similar(preview));
    }

    pub(super) fn show_tolerance(&mut self, position: Vector2, preview: Preview) {
        let p = self.image_position(position);
        let sample = Sample::capture(
            &self.edit_rows(),
            (p.x as i32).clamp(0, self.width - 1),
            (p.y as i32).clamp(0, self.height - 1),
        );
        let mut color =
            load::<PackedScene>("res://scenes/color_swatch.tscn").instantiate_as::<Button>();
        color.set_name("MatchColor");
        let mut chip = color.get_node_as::<ColorRect>("Chip");
        chip.set_color(rgba(sample.center()));
        let popup = color.get_node_as::<PopupPanel>("Popup");
        color.set_tooltip_text(
            "Adjust the sampled color used for matching. Brush color stays unchanged.",
        );
        self.base_mut().add_child(&color);

        let mut field = DragField::new_alloc();
        field.set_name("Tolerance");
        field.set("caption", &GString::from("Tolerance").to_variant());
        field.set("precision", &1i32.to_variant());
        field.set("sensitivity", &0.25f64.to_variant());
        field.set("show_progress", &true.to_variant());
        field.set_min(0.);
        field.set_max(300.);
        field.set_step(0.1);
        field.set_value_no_signal(self.fill_tolerance as f64);
        self.base_mut().add_child(&field);
        let size = self.base().get_size();
        let bottom = size.y - self.timeline_height();
        let width = (size.x - self.right_inset).clamp(120., 236.);
        let x_max = (size.x - self.right_inset - width).max(0.);
        let mut pos = Vector2::new(
            (position.x + 16.).clamp(0., x_max),
            (position.y + 16.).clamp(0., (bottom - 36.).max(0.)),
        );
        if matches!(self.tool, FILL | SIMILAR) {
            let panel = self.loupe_panel();
            if pos.x < panel.end().x + 8. && pos.y + 40. > panel.position.y {
                if panel.end().x + 8. <= x_max {
                    pos.x = panel.end().x + 8.;
                } else {
                    pos.y = (panel.position.y - 40.).max(0.);
                }
            }
        }
        if pos.x < 76. && pos.y < 380. {
            pos.x = 76.0_f32.min(x_max);
        }
        // Connected selections sample the original pixels along the gesture.
        let connected = matches!(preview, Preview::Connected(_));
        color.set_visible(!connected);
        let offset = if connected { 0. } else { 36. };
        color.set_size(Vector2::splat(32.));
        color.set_position(pos);
        field.set_size(Vector2::new(width - offset, 32.));
        field.set_position(pos + Vector2::new(offset, 0.));
        self.tolerance = Some(Tolerance {
            field,
            color,
            chip,
            popup,
            sample,
            preview,
        });
        self.update_tolerance();
        self.base_mut().queue_redraw();
    }

    pub(super) fn update_tolerance(&mut self) {
        let Some(t) = self.tolerance.as_mut() else {
            return;
        };
        let target = t.target();
        let tolerance = t.field.get_value() as f32;
        self.fill_tolerance = tolerance;
        match &mut t.preview {
            Preview::Connected(preview) => {
                if let Some(mask) = preview.update(tolerance) {
                    self.display_selection(mask);
                }
            }
            Preview::Similar(preview) => {
                if let Some(mask) = preview.update(target, tolerance) {
                    self.display_selection(mask);
                }
            }
            Preview::Fill(preview) => {
                let changed = preview.set_reference(target);
                let dirty = preview.set_tolerance(tolerance);
                if !dirty.is_empty() {
                    if self.mask_paint {
                        self.document.bind_mut().replace_mask_rows(preview.rows());
                    } else {
                        self.document
                            .bind_mut()
                            .set_active_rows(preview.rows().clone());
                    }
                    let rect = Rect2i::new(
                        Vector2i::new(dirty.x0 as i32, dirty.y0 as i32),
                        Vector2i::new((dirty.x1 - dirty.x0) as i32, (dirty.y1 - dirty.y0) as i32),
                    );
                    self.invalidate_region(rect);
                }
                if changed {
                    self.base_mut().queue_redraw();
                }
            }
        }
    }

    pub(super) fn commit_tolerance(&mut self) {
        self.update_tolerance();
        let Some(t) = self.tolerance.take() else {
            return;
        };
        if let Preview::Fill(preview) = &t.preview {
            if self.mask_paint {
                self.sync_surface();
            } else {
                self.surface.bind_mut().set_rows(preview.rows());
            }
            self.document.bind_mut().commit_action();
            self.emit_document_changed();
        } else {
            self.document
                .bind_mut()
                .record_selection(self.selection.mask.clone());
        }
        t.close();
        self.base_mut().queue_redraw();
    }

    pub(super) fn cancel_fill_preview(&mut self) -> bool {
        matches!(
            self.tolerance.as_ref().map(|t| &t.preview),
            Some(Preview::Fill(_))
        ) && self.cancel_tolerance()
    }

    pub fn cancel_tolerance(&mut self) -> bool {
        let Some(t) = self.tolerance.take() else {
            return false;
        };
        match &t.preview {
            Preview::Connected(preview) => self.display_selection(preview.original.clone()),
            Preview::Similar(preview) => self.display_selection(preview.original.clone()),
            Preview::Fill(_) => {
                self.document.bind_mut().cancel_action();
                self.invalidate_all();
                self.emit_document_changed();
            }
        }
        t.close();
        self.base_mut().queue_redraw();
        true
    }

    pub fn finish_tolerance_if_outside(&mut self) {
        let Some(t) = self.tolerance.as_ref() else {
            return;
        };
        if t.popup.is_visible() {
            return;
        }
        let mouse = self.base().get_local_mouse_position();
        if !t.field.get_rect().contains_point(mouse)
            && !(t.color.is_visible() && t.color.get_rect().contains_point(mouse))
        {
            self.commit_tolerance();
        }
    }
}
