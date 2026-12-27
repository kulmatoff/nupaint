use super::*;

#[godot_api(secondary)]
impl LabPicker {
    #[func]
    pub(super) fn _on_harmony_changed(&mut self, _index: i64) {
        self.harmony_dirty = true;
    }

    #[func]
    pub(super) fn _on_harmony_swatch_input(&mut self, event: Gd<InputEvent>, color: Color) {
        if Self::is_right_press(event) {
            self.add_saved_color(color, true);
        }
    }

    #[func]
    pub(super) fn _save_harmony(&mut self) {
        if self.harmony_dirty {
            self.refresh_harmony();
        }

        let colors = self.harmony_colors.clone();

        for color in colors {
            self.add_saved_color(color, false);
        }

        self.save_palette();
        self.rebuild_saved_colors();
    }

    pub(super) fn harmony_angles(&self) -> &'static [f32] {
        let mode = self
            .base()
            .get_node_as::<OptionButton>("%HarmonyMode")
            .get_selected();

        match mode {
            0 => &[-30.0, 0.0, 30.0],
            1 => &[0.0, 180.0],
            2 => &[0.0, 150.0, 210.0],
            3 => &[0.0, 120.0, 240.0],
            4 => &[0.0, 60.0, 180.0, 240.0],
            _ => &[0.0],
        }
    }

    pub(super) fn refresh_harmony(&mut self) {
        self.harmony_dirty = false;

        let mut grid = self.base().get_node_as::<Container>("%HarmonyColors");

        Self::clear_container(&mut grid);

        self.harmony_colors.clear();

        let mut base = LabColor::rgb_to_lch(self.selected_color);

        if base.y < 0.001 {
            base.z = self.lch.z;
        }

        let owner = self.to_gd();

        for &offset in self.harmony_angles() {
            let hue = (base.z + offset).rem_euclid(360.0);

            let neutral = base.y < 0.001;
            let approximate =
                offset != 0.0 && (neutral || !LabColor::is_lch_in_gamut(base.x, base.y, hue));
            let color = if offset == 0.0 {
                self.selected_color
            } else {
                LabColor::map_lch_to_rgb(base.x, base.y, hue)
            };
            let mut swatch = Self::make_swatch(color, Vector2::new(38.0, 38.0));
            swatch.set_v_size_flags(godot::classes::control::SizeFlags::EXPAND_FILL);
            if approximate {
                swatch.set_text("≈");
                swatch.add_theme_font_size_override("font_size", 18);
                let ink = if color.luminance() > 0.5 {
                    Color::BLACK
                } else {
                    Color::WHITE
                };
                for state in [
                    "font_color",
                    "font_hover_color",
                    "font_pressed_color",
                    "font_hover_pressed_color",
                ] {
                    swatch.add_theme_color_override(state, ink);
                }
                let reason = if neutral {
                    "Neutral color has no distinct hue"
                } else {
                    "Chroma reduced to fit sRGB"
                };
                swatch.set_tooltip_text(
                    format!("{} · Approximation · {reason}", Self::hex(color)).as_str(),
                );
            }
            self.harmony_colors.push(color);

            swatch.connect(
                "pressed",
                &owner.callable("_select_swatch").bind(&[color.to_variant()]),
            );

            swatch.connect(
                "gui_input",
                &owner
                    .callable("_on_harmony_swatch_input")
                    .bind(&[color.to_variant()]),
            );

            grid.add_child(&swatch);
        }
    }
}
