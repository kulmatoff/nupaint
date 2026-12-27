use super::*;

impl PaintCanvas {
    pub(super) fn mouse_button(&mut self, event: Gd<InputEventMouseButton>) {
        let position = event.get_position();
        let button = event.get_button_index();

        self.mouse_position = position;

        if button == MouseButton::MIDDLE {
            if event.is_pressed() && self.interaction == Interaction::None && self.guide_drag == 0 {
                self.interaction = Interaction::MiddlePan;
            } else if !event.is_pressed() && self.interaction == Interaction::MiddlePan {
                self.interaction = Interaction::None;
            }
            self.base_mut().accept_event();
            return;
        }
        if matches!(button, MouseButton::WHEEL_UP | MouseButton::WHEEL_DOWN) {
            if event.is_pressed() && self.interaction == Interaction::None && self.guide_drag == 0 {
                let step = event.get_factor() as f32;
                let amount = if step > 0. { step } else { 1. };
                self.zoom_at(
                    position,
                    1.25_f32.powf(if button == MouseButton::WHEEL_UP {
                        amount
                    } else {
                        -amount
                    }),
                );
            }
            self.base_mut().accept_event();
            return;
        }
        if button == MouseButton::RIGHT
            && self.tool == FILL
            && event.is_pressed()
            && self.transform.is_none()
            && self.interaction == Interaction::None
            && self.canvas_rect.contains_point(position)
            && !self
                .navigator()
                .is_some_and(|n| n.preview.grow(5.).contains_point(position))
        {
            self.fill(position, true);
            self.base_mut().accept_event();
            return;
        }
        if button != MouseButton::LEFT {
            return;
        }

        if self.transform.is_some() {
            self.transform_button(&event);
            self.base_mut().accept_event();
            return;
        }
        if self.guide_press(&event) {
            self.base_mut().accept_event();
            return;
        }
        if !event.is_pressed() {
            if self.interaction.uses_left() {
                // Smoothed strokes already have their endpoint from the last motion.
                if self.interaction.is_stroke()
                    && (self.smoothing == 0.0 || self.small_pixel_pencil())
                {
                    let point = self.pencil_point(self.paint_point(position));

                    self.surface.bind_mut().stroke_to(point);
                }

                let point = self.image_position(position);
                if self.interaction == Interaction::Select {
                    self.extend_selection(point);
                }
                if self.interaction == Interaction::Warp {
                    self.warp_to(self.paint_point(position), true);
                }
                if self.interaction == Interaction::Lasso {
                    let point = self.image_position(position);

                    self.lasso.push(point);
                }

                self.finish_interaction();

                self.base_mut().accept_event();
            }

            return;
        }

        if self.interaction != Interaction::None {
            return;
        }

        if !self.use_loupe()
            && let Some(nav) = self.navigator()
        {
            if nav.preview.grow(5.0).contains_point(position) {
                if button == MouseButton::LEFT && Input::singleton().is_key_pressed(Key::SPACE) {
                    self.finish_interaction();
                    self.interaction = Interaction::Navigate;
                    self.navigator_grab = nav
                        .visible
                        .filter(|rect| rect.contains_point(position))
                        .map_or(Vector2::ZERO, |rect| position - rect.center());
                    self.navigate(&nav, position);
                }
                // Never paint underneath the overview.
                self.base_mut().accept_event();
                return;
            }
        }

        if button == MouseButton::LEFT {
            let input = Input::singleton();

            let pan = input.is_key_pressed(Key::SPACE) || input.is_key_pressed(Key::H);

            let zoom = input.is_key_pressed(Key::Z) && !event.is_ctrl_pressed();

            if pan || zoom {
                self.finish_interaction();

                self.interaction = if pan {
                    Interaction::Pan
                } else {
                    Interaction::Zoom
                };

                self.zoom_anchor = position;

                self.base_mut().accept_event();
                self.base_mut().queue_redraw();

                return;
            }
        }

        if !matches!(self.tool, RECT | ELLIPSE | FREE | POLYGON)
            && !self.canvas_rect.contains_point(position)
            && !(self.repeats != 0
                && matches!(self.tool, BRUSH | ERASER)
                && Rect2::new(
                    self.canvas_rect.position - self.canvas_rect.size,
                    self.canvas_rect.size * 3.,
                )
                .contains_point(position))
        {
            return;
        }

        if self.tool == SIMILAR {
            let mode = event.is_shift_pressed() as u8 + 2 * event.is_alt_pressed() as u8;
            self.start_similar(position, mode);
        } else if (RECT..=MAGNETIC).contains(&self.tool) {
            self.start_selection(self.image_position(position), &event);
        } else if event.is_alt_pressed() || self.tool == PICKER {
            self.interaction = Interaction::Pick;

            self.pick(position);
        } else if (event.is_shift_pressed() || event.is_ctrl_pressed())
            && matches!(self.tool, BRUSH | BLUR | SMEAR | ERASER | PUSH..=CCW)
        {
            self.adjust_origin = position;
            self.interaction = if event.is_ctrl_pressed() {
                Interaction::Softness
            } else {
                Interaction::Size
            };
        } else {
            match self.tool {
                crate::tools::GRADIENT
                    if self.mask_paint || self.document.bind().active_visible() =>
                {
                    self.zoom_anchor = position;
                    self.interaction = Interaction::Gradient;
                }
                PUSH..=CCW => {
                    if self.mask_paint || self.document.bind().can_warp() {
                        self.document.bind_mut().begin_action();
                        let i = self.document.bind().selected_layer() as usize;
                        if !self.mask_paint {
                            self.document.bind_mut().remember_warp(i);
                        }
                        self.interaction = Interaction::Warp;
                        self.warp_last = self.paint_point(position);
                        if self.tool != PUSH {
                            self.warp_dab(self.warp_last, Vector2::ZERO, 1.);
                        }
                    }
                }
                BRUSH | BLUR | SMEAR | ERASER => {
                    self.begin_stroke(position);
                }

                FILL => {
                    self.fill(position, false);
                }

                LASSO => {
                    if self.mask_paint || self.document.bind().active_visible() {
                        let point = self.paint_point(position);

                        self.lasso.clear();
                        self.lasso.push(point);

                        self.interaction = Interaction::Lasso;
                    }
                }

                _ => {}
            }
        }

        self.base_mut().accept_event();

        self.base_mut().queue_redraw();
    }

    pub(super) fn mouse_motion(&mut self, event: Gd<InputEventMouseMotion>) {
        let position = event.get_position();
        let relative = event.get_relative();

        self.mouse_position = position;

        if self.transform.is_some() && self.interaction != Interaction::MiddlePan {
            self.transform_motion(&event);
            self.base_mut().accept_event();
            return;
        }
        if self.guide_drag != 0 {
            self.move_guide(position, event.is_shift_pressed());
            return;
        }
        match self.interaction {
            Interaction::Navigate => {
                if !Input::singleton().is_key_pressed(Key::SPACE) {
                    self.finish_interaction();
                } else if let Some(nav) = self.navigator() {
                    self.navigate(&nav, position);
                }
            }

            Interaction::MiddlePan | Interaction::Pan => {
                self.fit_view = false;
                self.view_offset += relative;

                self.resize_canvas();
            }

            Interaction::Zoom => {
                let factor = (relative.x * 0.008).exp();

                self.zoom_at(self.zoom_anchor, factor);
            }

            Interaction::Size => {
                self.brush_size = (self.brush_size * (relative.x * 0.01).exp()).clamp(1.0, 512.0);
            }

            Interaction::Softness => {
                self.brush_softness = (self.brush_softness + relative.x * 0.005).clamp(0.0, 1.0);
            }

            Interaction::Select => self.extend_selection(self.image_position(position)),
            Interaction::Warp => self.warp_to(self.paint_point(position), false),
            Interaction::Paint => {
                let point = self.paint_point(position);

                self.filtered = if self.small_pixel_pencil() {
                    point
                } else {
                    self.filtered.lerp(point, 1. - self.smoothing)
                };
                let point = self.pencil_point(self.filtered);
                if self.tool == BRUSH && !self.pencil && self.tip == crate::stroke::Tip::PressureInk
                {
                    // Smooth pointer speed in screen pixels/s across event rates and zoom levels.
                    let now = std::time::Instant::now();
                    let dt = now.duration_since(self.ink_time).as_secs_f32().max(0.0001);
                    self.ink_time = now;
                    self.ink_speed +=
                        (relative.length() / dt - self.ink_speed) * (1. - (-dt / 0.045).exp());
                    let weight = if event.is_shift_pressed() {
                        0.
                    } else if event.is_ctrl_pressed() {
                        1.
                    } else {
                        1. / (1. + (self.ink_speed / 470.).powi(2))
                    };
                    let pressure = self.ink_min + (1. - self.ink_min) * weight;
                    self.surface
                        .bind_mut()
                        .stroke_with_pressure(point, pressure);
                } else {
                    self.surface.bind_mut().stroke_to(point);
                }
            }

            Interaction::Lasso => {
                let point = self.paint_point(position);

                let append = self
                    .lasso
                    .last()
                    .map(|last| last.distance_to(point) >= 1.0)
                    .unwrap_or(true);

                if append {
                    self.lasso.push(point);
                }
            }

            Interaction::Pick => {
                self.pick(position);
            }

            Interaction::Gradient | Interaction::None => {}
        }

        self.base_mut().queue_redraw();
        self.base_mut().accept_event();
    }
}
