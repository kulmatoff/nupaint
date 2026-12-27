use super::*;
impl PaintMain {
    fn clip_boundary(&self, pos: Vector2) -> Option<i32> {
        let scroll = self.base().get_node_as::<Control>("%LayerScroll");
        if !scroll.get_global_rect().contains_point(pos) {
            return None;
        }
        let rows = self.base().get_node_as::<Control>("%Layers");
        let doc = self.canvas().bind().document.clone();
        let doc = doc.bind();
        for k in 0..rows.get_child_count() {
            let row = rows.get_child(k)?.cast::<Control>();
            if !row.is_visible_in_tree() {
                continue;
            }
            let rect = row.get_global_rect();
            let i = (doc.layer_count() - 1 - k) as usize;
            if (pos.y - rect.position.y).abs() <= 5. {
                return doc.neighbor(i, true).map(|n| n as i32);
            }
            if (pos.y - rect.position.y - rect.size.y).abs() <= 5.
                && (!doc.folder(i) || doc.collapsed(i))
                && doc.neighbor(i, false).is_some()
            {
                return Some(i as i32);
            }
        }
        None
    }
    pub(super) fn handle_input(&mut self, event: Gd<InputEvent>) {
        if self.base().has_meta("editing_art") {
            return;
        }
        if let Ok(button) = event.clone().try_cast::<InputEventMouseButton>() {
            if button.is_pressed() {
                self.layer_focus = false;
            }
            if button.is_pressed()
                && button.is_alt_pressed()
                && button.get_button_index() == MouseButton::LEFT
                && self.rename_index.is_none()
            {
                if let Some(i) = self.clip_boundary(button.get_position()) {
                    self.consume_input();
                    self.document_action("toggle_clipping", &[i.to_variant()]);
                    return;
                }
            }
            if button.is_pressed() && self.rename_index.is_some() {
                if let Some(editor) = self.rename_editor() {
                    if !editor
                        .get_global_rect()
                        .contains_point(button.get_position())
                    {
                        self.end_rename(true);
                    }
                }
            }
            if button.get_button_index() == MouseButton::LEFT {
                self.finish_opacity();
            }
            if button.is_pressed()
                && matches!(
                    button.get_button_index(),
                    MouseButton::LEFT | MouseButton::RIGHT
                )
            {
                self.canvas().bind_mut().finish_tolerance_if_outside();
            }

            return;
        }

        let Ok(key) = event.try_cast::<InputEventKey>() else {
            return;
        };

        if self
            .base()
            .get_node_as::<godot::classes::AcceptDialog>("%Shaders")
            .is_visible()
        {
            return;
        }
        if !key.is_pressed() || key.is_echo() {
            return;
        }

        self.finish_opacity();
        let code = key.get_keycode();

        if self.rename_index.is_some() {
            if matches!(code, Key::ESCAPE | Key::ENTER | Key::KP_ENTER) {
                self.end_rename(code != Key::ESCAPE);
                self.consume_input();
            }
            return;
        }
        // Global shortcuts take precedence over GUI input.
        if key.is_ctrl_pressed() {
            match code {
                Key::Z => {
                    self.consume_input();

                    if key.is_shift_pressed() {
                        self.redo();
                    } else {
                        self.undo();
                    }

                    return;
                }

                Key::Y => {
                    self.consume_input();
                    self.redo();
                    return;
                }

                Key::N if key.is_shift_pressed() => {
                    self.consume_input();
                    self.open_new_file();
                    return;
                }

                Key::TAB if self.tabs.len() > 1 => {
                    self.consume_input();
                    let n = self.tabs.len();
                    self.activate(
                        (self.active + if key.is_shift_pressed() { n - 1 } else { 1 }) % n,
                    );
                    return;
                }
                Key::W => {
                    self.consume_input();
                    self.ask_close();
                    return;
                }
                Key::O => {
                    self.consume_input();
                    self.project_dialog("%OpenProject");
                    return;
                }
                Key::S => {
                    self.consume_input();
                    if key.is_alt_pressed() {
                        self.open_save_dialog();
                    } else {
                        self.save_current(key.is_shift_pressed());
                    }
                    return;
                }

                _ => {}
            }
        }

        // Do not interrupt ordinary text editing.
        if let Some(viewport) = self.base().get_viewport() {
            if let Some(focus) = viewport.gui_get_focus_owner() {
                if focus.is_in_group("timeline_editor") && key.is_ctrl_pressed() && code == Key::T {
                    let mut focus = focus;
                    focus.release_focus();
                } else if focus.clone().try_cast::<LineEdit>().is_ok()
                    || focus.try_cast::<TextEdit>().is_ok()
                {
                    return;
                }
            }
        }

        if key.is_ctrl_pressed() {
            match code {
                Key::C | Key::V if !key.is_shift_pressed() => {
                    self.canvas_clipboard(code == Key::C);
                    self.consume_input();
                    return;
                }
                Key::G if key.is_alt_pressed() => {
                    self.layer_command(11);
                    self.consume_input();
                    return;
                }
                Key::G => {
                    self.layer_command(if key.is_shift_pressed() { 8 } else { 7 });
                    self.consume_input();
                    return;
                }
                Key::T => {
                    self.canvas().bind_mut().begin_transform();
                    self.consume_input();
                    return;
                }
                Key::KEY_0 => {
                    self.canvas().bind_mut().fit_canvas();
                    self.consume_input();
                    return;
                }

                Key::KEY_1 => {
                    self.canvas().bind_mut().set_canvas_zoom(1.0);
                    self.consume_input();
                    return;
                }

                Key::KEY_2 => {
                    self.canvas().bind_mut().set_canvas_zoom(2.0);
                    self.consume_input();
                    return;
                }

                Key::PLUS | Key::EQUAL | Key::KP_ADD => {
                    self.canvas().bind_mut().zoom_canvas_step(1.0);
                    self.consume_input();
                    return;
                }

                Key::MINUS | Key::KP_SUBTRACT => {
                    self.canvas().bind_mut().zoom_canvas_step(-1.0);
                    self.consume_input();
                    return;
                }

                Key::I if !key.is_shift_pressed() && self.canvas().bind().mask_paint => {
                    self.document_action("mask_command", &["invert".to_variant()]);
                    self.consume_input();
                    return;
                }
                Key::I if key.is_shift_pressed() => {
                    self.select_tool(32);
                    self.consume_input();
                    return;
                }
                Key::D => {
                    let mut canvas = self.canvas();

                    canvas.bind_mut().selection_command(31);
                    canvas.queue_redraw();

                    self.consume_input();
                    return;
                }

                Key::J if key.is_shift_pressed() => {
                    self.canvas().bind_mut().transfer_selected_pixels(true);
                    self.consume_input();
                    return;
                }
                Key::J | Key::UP | Key::DOWN | Key::E => {
                    self.layer_command(match code {
                        Key::J => 0,
                        Key::UP => 1,
                        Key::DOWN => 2,
                        _ => 3,
                    });
                    self.consume_input();
                    return;
                }

                Key::N => {
                    self.add_layer();
                    self.consume_input();
                    return;
                }

                _ => {}
            }

            if code == Key::A {
                let mut canvas = self.canvas();

                {
                    let mut state = canvas.bind_mut();

                    state.finish_interaction();
                    state.selection_command(30);
                }

                canvas.queue_redraw();

                self.consume_input();
            }

            return;
        }

        if key.is_alt_pressed() {
            return;
        }

        if code == Key::X && !key.is_ctrl_pressed() && self.canvas().bind().mask_paint {
            self.base()
                .get_node_as::<godot::classes::Node>("LayerMasks")
                .call("swap_color", &[]);
            self.consume_input();
            return;
        }
        if let Some(tool) = crate::tools::shortcut(code, key.is_shift_pressed()) {
            self.select_tool(tool);
            self.consume_input();
            return;
        }
        match code {
            Key::BRACKETLEFT | Key::BRACKETRIGHT => {
                let direction: f32 = if code == Key::BRACKETRIGHT { 1.0 } else { -1.0 };

                let mut canvas = self.canvas();

                {
                    let mut state = canvas.bind_mut();

                    if key.is_shift_pressed() {
                        state.brush_softness =
                            (state.brush_softness - direction * 0.1).clamp(0.0, 1.0);
                    } else {
                        state.brush_size =
                            (state.brush_size * 1.15_f32.powf(direction)).clamp(1.0, 512.0);
                    }
                }

                canvas.queue_redraw();
            }

            Key::SPACE | Key::H | Key::Z => {
                // Prevent focused buttons from handling
                // temporary canvas-navigation shortcuts.
            }
            Key::M => self.canvas().bind_mut().mirror(),
            Key::DELETE if self.canvas().bind().mask_paint => {
                self.canvas().bind_mut().clear_layer()
            }
            Key::DELETE if self.layer_focus => self.delete_layer(),
            Key::DELETE => self.select_tool(34),

            Key::ESCAPE => {
                let mut canvas = self.canvas();

                {
                    let mut state = canvas.bind_mut();

                    if state.cancel_transform() {
                        return;
                    }
                    state.cancel_lasso();
                    if !state.cancel_tolerance() {
                        state.cancel_selection();
                    }
                }

                canvas.queue_redraw();
            }

            Key::ENTER | Key::KP_ENTER => {
                let mut canvas = self.canvas();
                let mut state = canvas.bind_mut();
                state.finish_interaction();
                state.finish_polygon();
            }

            _ => return,
        }

        self.consume_input();
    }
}
