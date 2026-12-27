use super::*;
impl PaintMain {
    pub(super) fn setup(&mut self) {
        let owner = self.to_gd();

        self.setup_workspace();
        self.style_picker_scroll();
        for (name, method) in [
            ("%SaveProject", "save_project"),
            ("%OpenProject", "open_project"),
            ("%ImportImage", "import_image"),
        ] {
            self.base()
                .get_node_as::<FileDialog>(name)
                .connect("file_selected", &owner.callable(method));
        }
        self.setup_tools();
        self.eye_open = Self::make_eye_icon(true);
        self.eye_closed = Self::make_eye_icon(false);

        let mut picker = self.picker();
        let mut canvas = self.canvas();

        picker.connect("color_changed", &owner.callable("color_changed"));

        canvas.connect("color_picked", &picker.callable("set_rgb_color"));

        canvas.connect("document_changed", &owner.callable("refresh"));

        canvas.bind_mut().brush_color = picker.bind().get_selected_color();

        for (name, method) in [
            ("%AddLayer", "add_layer"),
            ("%NewGroup", "add_group"),
            ("%DeleteLayer", "delete_layer"),
        ] {
            let mut button = self.base().get_node_as::<Button>(name);

            button.connect("pressed", &owner.callable(method));
        }

        let mut menu = self
            .base()
            .get_node_as::<godot::classes::PopupMenu>("%LayerMenu");
        for (id, label) in [
            (0, "Duplicate    Ctrl+J"),
            (1, "Move Up    Ctrl+↑"),
            (2, "Move Down    Ctrl+↓"),
            (3, "Merge Down    Ctrl+E"),
            (4, "Flatten Image"),
            (5, "Free Transform    Ctrl+T"),
            (6, "Delete layer (Del)"),
            (7, "Group layers    Ctrl+G"),
            (8, "Ungroup layers    Ctrl+Shift+G"),
            (9, "Layer shader settings…"),
            (10, "Group shader settings…"),
            (11, "Create Clipping Mask    Ctrl+Alt+G"),
            (14, "Edit artwork"),
            (15, "Rasterize artwork"),
            (56, "Bake particles to drawings"),
            (57, "Reset Smart Object warp"),
        ] {
            if id == 3 {
                menu.add_separator();
            }
            menu.add_item_ex(label).id(id).done();
        }
        menu.set_item_tooltip(5,"Combine visible layers into one and discard hidden layers. Undo restores the original layers.");
        menu.connect("id_pressed", &owner.callable("layer_command"));
        let mut modes = self.base().get_node_as::<OptionButton>("%Blend");
        for mode in crate::paint_document::BLENDS {
            modes.add_item(mode);
        }
        modes.connect("item_selected", &owner.callable("change_blend"));

        self.base()
            .get_node_as::<FileDialog>("%SaveDialog")
            .connect("file_selected", &owner.callable("save_png"));

        self.base()
            .get_node_as::<Button>("%FoldSidebar")
            .connect("pressed", &owner.callable("fold_sidebar"));

        {
            let menu = self.base().get_node_as::<MenuButton>("%FileMenu");

            if let Some(mut popup) = menu.get_popup() {
                popup.add_item_ex("New File    Ctrl+Shift+N").id(0).done();

                popup.add_separator();

                popup
                    .add_item_ex("Open Image or Project…    Ctrl+O")
                    .id(2)
                    .done();
                popup.add_item_ex("Open Image from Clipboard").id(7).done();
                popup.connect(
                    "about_to_popup",
                    &owner.callable("refresh_clipboard_action"),
                );
                let mut recent = godot::classes::PopupMenu::new_alloc();
                recent.connect("id_pressed", &owner.callable("open_recent"));
                popup.add_submenu_node_item("Recent Projects", &recent);
                self.recent = Some(recent);
                self.refresh_recent(None);
                popup.add_item_ex("Add Image as Layer…").id(5).done();
                popup
                    .add_item_ex("Add Image from Clipboard as Layer")
                    .id(8)
                    .done();
                popup.add_separator();
                popup.add_item_ex("Save Project    Ctrl+S").id(3).done();
                popup
                    .add_item_ex("Save Project As…    Ctrl+Shift+S")
                    .id(4)
                    .done();
                popup.add_separator();
                popup
                    .add_item_ex("Export as PNG    Ctrl+Alt+S")
                    .id(1)
                    .done();

                popup.connect("id_pressed", &owner.callable("file_menu_action"));
            }

            let mut dialog = self.base().get_node_as::<ConfirmationDialog>("%NewFile");

            dialog.connect("confirmed", &owner.callable("create_new_file"));
        }

        {
            let mut presets = self.base().get_node_as::<OptionButton>("%NewPreset");

            for (name, _, _) in FILE_PRESETS {
                presets.add_item(*name);
            }

            presets.connect("item_selected", &owner.callable("new_preset_selected"));

            self.base()
                .get_node_as::<Button>("%SwapDimensions")
                .connect("pressed", &owner.callable("swap_dimensions"));

            for name in ["%NewWidth", "%NewHeight"] {
                self.base()
                    .get_node_as::<LineEdit>(name)
                    .connect("text_changed", &owner.callable("dimension_changed"));
            }

            self.base()
                .get_node_as::<ConfirmationDialog>("%NewFile")
                .set_hide_on_ok(false);
        }

        self.select_tool(0);
        self.refresh();
    }
}
