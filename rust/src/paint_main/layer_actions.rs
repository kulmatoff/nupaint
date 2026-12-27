use super::*;

#[godot_api(secondary)]
impl PaintMain {
    #[func]
    pub(super) fn refresh(&mut self) {
        self.finish_opacity();

        let canvas = self.canvas();
        let document = canvas.bind().document.clone();
        let state = document.bind();

        self.base()
            .get_node_as::<MenuButton>("%FileMenu")
            .set_tooltip_text(
                format!("{} × {}", state.document_width(), state.document_height(),).as_str(),
            );

        self.rename_index = None;
        self.rebuild_layers(&state);
        self.base_mut().call_deferred("reveal_layer", &[]);
    }

    #[func]
    pub(super) fn reveal_layer(&self) {
        let doc = self.canvas().bind().document.clone();
        let doc = doc.bind();
        let list = self
            .base()
            .get_node_as::<godot::classes::VBoxContainer>("%Layers");
        let index = doc.layer_count() - 1 - doc.selected_layer();
        if index < 0 || index >= list.get_child_count() {
            return;
        }
        if let Some(row) = list.get_child(index) {
            self.base()
                .get_node_as::<godot::classes::ScrollContainer>("%LayerScroll")
                .ensure_control_visible(&row.cast::<Control>());
        }
    }

    #[func]
    pub(super) fn layer_context(&mut self, event: Gd<InputEvent>, index: i32) {
        let Ok(button) = event.try_cast::<InputEventMouseButton>() else {
            return;
        };
        if button.get_button_index() != MouseButton::RIGHT || !button.is_pressed() {
            return;
        }
        let mut canvas = self.canvas();
        canvas.bind_mut().finish_interaction();
        let mut doc = canvas.bind().document.clone();
        if !doc.bind().chosen(index as usize) {
            doc.call("choose_many", &[index.to_variant(), 0.to_variant()]);
        }
        doc.bind_mut().focus_member(index as usize);
        self.layer_focus = true;
        canvas.bind_mut().reload_document();
        let state = doc.bind();
        let mut menu = self
            .base()
            .get_node_as::<godot::classes::PopupMenu>("%LayerMenu");
        let i = index as usize;
        let clip = menu.get_item_index(11);
        menu.set_item_text(
            clip,
            if state.clipped(i) {
                "Release Clipping Mask    Ctrl+Alt+G"
            } else {
                "Create Clipping Mask    Ctrl+Alt+G"
            },
        );
        menu.set_item_disabled(clip, state.neighbor(i, false).is_none());
        menu.set_item_disabled(1, state.neighbor(i, true).is_none());
        menu.set_item_disabled(2, state.neighbor(i, false).is_none());
        for (id, disabled) in [
            (8, !state.folder(i) && state.depth(i) == 0),
            (9, state.folder(i)),
            (10, !state.folder(i)),
        ] {
            let item = menu.get_item_index(id);
            menu.set_item_disabled(item, disabled);
        }
        let kind = state.layer_kind(index).to_string();
        let bake = menu.get_item_index(56);
        menu.set_item_disabled(bake, kind != "✦");
        let reset_warp = menu.get_item_index(57);
        menu.set_item_disabled(reset_warp, kind != "O");
        let edit = menu.get_item_index(14);
        if kind == "◇" {
            if edit >= 0 {
                menu.remove_item(edit);
            }
        } else if edit < 0 {
            menu.add_item_ex("Edit artwork").id(14).done();
        }
        let edit = menu.get_item_index(14);
        if edit >= 0 {
            menu.set_item_disabled(edit, state.folder(i) || kind == "O");
            menu.set_item_text(
                edit,
                if kind.is_empty() || kind == "O" {
                    "Convert to Smart Object"
                } else if kind == "✦" {
                    "Particle Layer settings…"
                } else if kind == "▧" {
                    "Noise settings…"
                } else if kind == "◆" {
                    "Edit mod layer"
                } else if kind == "T" {
                    "Edit text"
                } else {
                    "Edit artwork"
                },
            );
        }
        let raster = menu.get_item_index(15);
        menu.set_item_text(
            raster,
            if kind.is_empty() {
                "Rasterize layer"
            } else if kind == "O" {
                "Rasterize Smart Object"
            } else if kind == "✦" {
                "Rasterize current particle frame"
            } else if kind == "▧" {
                "Rasterize noise"
            } else if kind == "◆" {
                "Rasterize mod layer"
            } else if kind == "T" {
                "Rasterize text"
            } else {
                "Rasterize shape"
            },
        );
        menu.set_item_disabled(raster, kind.is_empty());
        menu.set_item_disabled(4, !state.can_merge_down(index as usize));
        menu.set_item_disabled(
            5,
            state.layer_count() < 2 || !(0..state.layer_count()).any(|i| state.layer_visible(i)),
        );
        let pos = button.get_global_position();
        menu.popup_on_parent(Rect2i::new(
            Vector2i::new(pos.x as i32, pos.y as i32),
            Vector2i::ZERO,
        ));
        self.base_mut().call_deferred("refresh", &[]);
    }

    #[func]
    pub(super) fn layer_command(&mut self, id: i64) {
        self.finish_opacity();
        match id {
            0 => self.duplicate_layer(),
            1 => self.move_layer(1),
            2 => self.move_layer(-1),
            3 => self.document_action("merge_down", &[]),
            4 => self.document_action("flatten_image", &[]),
            6 => self.delete_layer(),
            7 | 8 => self.document_action("group_layers", &[(id == 8).to_variant()]),
            5 => self.canvas().bind_mut().begin_transform(),
            11 => {
                let i = self.canvas().bind().document.bind().selected_layer();
                self.document_action("toggle_clipping", &[i.to_variant()]);
            }
            14 => {
                let canvas = self.canvas();
                let doc = canvas.bind().document.clone();
                let kind = doc
                    .bind()
                    .layer_kind(doc.bind().selected_layer())
                    .to_string();
                if kind.is_empty() {
                    self.document_action("convert_smart", &[]);
                    return;
                }
                if kind == "O" || kind == "◇" {
                    return;
                }
                if matches!(
                    doc.bind()
                        .layer_kind(doc.bind().selected_layer())
                        .to_string()
                        .as_str(),
                    "✦" | "▧"
                ) {
                    self.base()
                        .get_node_as::<Node>("Generators")
                        .call_deferred("edit_layer", &[]);
                    return;
                }
                if doc
                    .bind()
                    .layer_kind(doc.bind().selected_layer())
                    .to_string()
                    == "◆"
                {
                    self.base()
                        .get_node_as::<Node>("ModHost")
                        .call_deferred("edit_layer", &[]);
                    return;
                }
                self.base()
                    .get_node_as::<Node>("ProjectBar/ToolsMenu")
                    .get("studio")
                    .to::<Gd<Node>>()
                    .get("artwork")
                    .to::<Gd<Node>>()
                    .call_deferred("edit", &[]);
            }
            15 => self.document_action("rasterize_artwork", &[]),
            56 => self.document_action("bake_particles", &[]),
            57 => self.document_action("reset_smart_warp", &[]),
            9 | 10 => {
                self.canvas().bind_mut().finish_interaction();
                let doc = self.canvas().bind().document.clone();
                let state = doc.bind();
                let i = state.selected_layer();
                let target = state.layer_name(i).to_string();
                if state.folder(i as usize) != (id == 10) {
                    return;
                }
                self.base()
                    .get_node_as::<godot::classes::AcceptDialog>("%Shaders")
                    .call_deferred(
                        "edit_shaders",
                        &[(id == 10).to_variant(), target.to_variant()],
                    );
            }
            _ => {}
        }
    }

    #[func]
    fn fold_group(&mut self, index: i32) {
        self.document_action("fold_group", &[index.to_variant()]);
    }
    #[func]
    fn drop_layers(&mut self, source: i32, target: i32, zone: i32) {
        self.document_action(
            "drop_layers",
            &[source.to_variant(), target.to_variant(), zone.to_variant()],
        );
    }
    #[func]
    pub(super) fn fold_sidebar(&mut self) {
        self.compact = !self.compact;
        self.apply_sidebar_mode();
        self.refresh();
    }

    #[func]
    pub(super) fn layer_eye_clicked(&mut self, index: i32) {
        self.document_action("toggle_layer_at", &[index.to_variant()]);
    }

    #[func]
    pub(super) fn choose_layer(&mut self, index: i32) {
        if self.rename_index.is_some() {
            return;
        }
        self.choose_with_alt(index, false);
    }
    #[func]
    fn choose_with_alt(&mut self, index: i32, alt: bool) {
        if alt {
            self.finish_opacity();
            let mut canvas = self.canvas();
            let mut state = canvas.bind_mut();
            state.finish_interaction();
            let document = state.document.clone();
            let mask = document
                .bind()
                .layer_selection_mask(index, state.perspective_preview);
            if let Some(mask) = mask {
                state.set_selection(mask);
            }
            return;
        }
        let input = godot::classes::Input::singleton();
        let mode = if input.is_key_pressed(Key::CTRL) {
            1
        } else if input.is_key_pressed(Key::SHIFT) {
            2
        } else {
            0
        };
        self.layer_focus = true;
        self.document_action("choose_many", &[index.to_variant(), mode.to_variant()]);
    }
    #[func]
    fn change_blend(&mut self, index: i64) {
        self.document_action("set_blend", &[index.to_variant()]);
    }

    #[func]
    fn add_group(&mut self) {
        self.document_action("add_group", &[]);
    }
    #[func]
    pub(super) fn add_layer(&mut self) {
        self.document_action("add_layer", &[]);
    }

    #[func]
    pub(super) fn delete_layer(&mut self) {
        self.document_action("delete_layer", &[]);
    }

    #[func]
    pub(super) fn duplicate_layer(&mut self) {
        let mut canvas = self.canvas();
        let mut state = canvas.bind_mut();
        state.finish_interaction();
        if state.has_selection() {
            state.transfer_selected_pixels(false);
        } else {
            drop(state);
            self.document_action("duplicate_layer", &[]);
        }
    }

    #[func]
    pub(super) fn move_layer(&mut self, direction: i32) {
        self.document_action("move_layer", &[direction.to_variant()]);
    }

    #[func]
    pub(super) fn change_opacity(&mut self, value: f64, index: i32) {
        if self.opacity_drag != Some(index) {
            self.finish_opacity();
            self.canvas().bind_mut().finish_interaction();
            self.canvas()
                .bind()
                .document
                .clone()
                .bind_mut()
                .begin_action();
            self.opacity_drag = Some(index);
        }
        let mut canvas = self.canvas();
        let mut state = canvas.bind_mut();
        state
            .document
            .bind_mut()
            .preview_opacity(index, (value / 100.0) as f32);
        state.invalidate_all();
    }

    #[func]
    pub(super) fn finish_opacity(&mut self) {
        if self.opacity_drag.take().is_some() {
            self.base_mut().call_deferred("refresh", &[]);
            self.canvas()
                .bind()
                .document
                .clone()
                .bind_mut()
                .commit_action();
        }
    }

    pub(super) fn document_action(&mut self, method: &str, args: &[Variant]) {
        let mut canvas = self.canvas();

        canvas.bind_mut().finish_interaction();

        let mut document = canvas.bind().document.clone();

        if canvas.bind().mask_paint
            && matches!(
                method,
                "add_layer"
                    | "delete_layer"
                    | "duplicate_layer"
                    | "group_layers"
                    | "merge_down"
                    | "flatten_image"
                    | "choose_many"
                    | "move_layer"
                    | "drop_layers"
            )
        {
            canvas.bind_mut().mask_painting(false);
        }
        document.call(method, args);

        canvas.bind_mut().reload_document();

        self.refresh();
    }
}
