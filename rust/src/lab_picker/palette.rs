use super::*;

#[godot_api(secondary)]
impl LabPicker {
    #[func]
    pub(super) fn _save_current_color(&mut self) {
        self.add_saved_color(self.selected_color, true);
    }

    #[func]
    pub(super) fn _select_swatch(&mut self, color: Color) {
        self.set_rgb_color(color);
    }

    #[func]
    pub(super) fn _on_saved_swatch_input(&mut self, event: Gd<InputEvent>, index: i64) {
        if Self::is_right_press(event) && index >= 0 && (index as usize) < self.saved_colors.len() {
            self.saved_colors.remove(index as usize);

            self.save_palette();
            self.rebuild_saved_colors();
        }
    }

    #[func]
    pub(super) fn _request_clear_palette(&mut self) {
        self.base()
            .get_node_as::<ConfirmationDialog>("%ClearPaletteDialog")
            .popup_centered();
    }

    #[func]
    pub(super) fn _clear_palette(&mut self) {
        self.saved_colors.clear();

        self.save_palette();
        self.rebuild_saved_colors();
    }

    pub(super) fn add_saved_color(&mut self, color: Color, refresh: bool) {
        let hex = Self::hex(color);

        if self
            .saved_colors
            .iter()
            .any(|existing| Self::hex(*existing) == hex)
        {
            return;
        }

        if self.saved_colors.len() >= MAX_SWATCHES {
            self.label("%StatusLabel")
                .set_text("Saved color limit reached.");

            return;
        }

        self.saved_colors.push(color);

        if refresh {
            self.save_palette();
            self.rebuild_saved_colors();
        }
    }

    pub(super) fn rebuild_saved_colors(&mut self) {
        let mut grid = self.base().get_node_as::<Container>("%SavedColors");

        Self::clear_container(&mut grid);

        let owner = self.to_gd();

        for color in [
            Color::BLACK,
            Color::WHITE,
            Color::from_rgba(242.0 / 255.0, 198.0 / 255.0, 160.0 / 255.0, 1.0),
        ] {
            let mut swatch = Self::make_swatch(color, Vector2::new(38.0, 38.0));

            swatch.connect(
                "pressed",
                &owner.callable("_select_swatch").bind(&[color.to_variant()]),
            );

            grid.add_child(&swatch);
        }

        for (index, &color) in self.saved_colors.iter().enumerate() {
            let mut swatch = Self::make_swatch(color, Vector2::new(38.0, 38.0));

            swatch.connect(
                "pressed",
                &owner.callable("_select_swatch").bind(&[color.to_variant()]),
            );

            swatch.connect(
                "gui_input",
                &owner
                    .callable("_on_saved_swatch_input")
                    .bind(&[(index as i64).to_variant()]),
            );

            grid.add_child(&swatch);
        }
    }

    pub(super) fn save_palette(&self) {
        let mut config = ConfigFile::new_gd();

        let mut colors = Array::<Color>::new();

        for &color in &self.saved_colors {
            colors.push(color);
        }

        config.set_value("palette", "colors", &colors.to_variant());

        if config.save(PALETTE_PATH) != Error::OK {
            godot_warn!("Could not save palette");
        }
    }

    #[func]
    fn reload_palette(&mut self) {
        self.saved_colors.clear();
        self.load_palette();
        self.rebuild_saved_colors();
    }
    pub(super) fn load_palette(&mut self) {
        let mut config = ConfigFile::new_gd();

        if config.load(PALETTE_PATH) != Error::OK {
            return;
        }

        let stored = config
            .get_value_ex("palette", "colors")
            .default(&Array::<Variant>::new().to_variant())
            .done();

        if let Ok(colors) = stored.try_to::<Array<Variant>>() {
            for value in colors.iter_shared() {
                if let Ok(color) = value.try_to::<Color>() {
                    self.add_saved_color(color, false);
                }
            }
        }
    }
}
