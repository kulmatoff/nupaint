use super::*;

#[godot_api(secondary)]
impl LabPicker {
    #[func]
    pub(super) fn _on_mode_changed(&mut self, index: i64) {
        if !self.initialized || !(0..MODES.len() as i64).contains(&index) {
            return;
        }

        self.mode = index as i32;

        self.lab = LabColor::rgb_to_lab(self.selected_color);

        self.sync_lch_from_lab();
        self.configure_mode();

        self.set_rgb_color(self.selected_color);
    }

    #[func]
    pub(super) fn _on_l_changed(&mut self, value: f64) {
        if !self.can_update() {
            return;
        }

        self.lab.x = value as f32;
        self.lch.x = value as f32;

        self.plane_dirty = true;

        self.update_selection();
    }

    #[func]
    pub(super) fn _on_x_changed(&mut self, value: f64) {
        if !self.can_update() {
            return;
        }

        if self.mode == 0 {
            self.lab.y = value as f32;
            self.sync_lch_from_lab();
        } else {
            self.lch.y = value as f32;
            self.sync_lab_from_lch();
        }

        self.strip_dirty = true;

        self.update_selection();
    }

    #[func]
    pub(super) fn _on_y_changed(&mut self, value: f64) {
        if !self.can_update() {
            return;
        }

        if self.mode == 0 {
            self.lab.z = value as f32;
            self.sync_lch_from_lab();
        } else {
            self.lch.z = (value as f32).rem_euclid(360.0);
            self.sync_lab_from_lch();
        }

        self.strip_dirty = true;

        self.update_selection();
    }

    pub(super) fn sync_lch_from_lab(&mut self) {
        let previous_hue = self.lch.z;

        self.lch = LabColor::lab_to_lch(self.lab.x, self.lab.y, self.lab.z);

        if self.lch.y < 0.001 {
            self.lch.z = previous_hue;
        }
    }

    pub(super) fn sync_lab_from_lch(&mut self) {
        self.lab = LabColor::lch_to_lab(self.lch.x, self.lch.y, self.lch.z);
    }

    pub(super) fn configure_mode(&mut self) {
        self.updating_controls = true;

        let mut menu = self.base().get_node_as::<MenuButton>("%Mode");
        if let Some(mut popup) = menu.get_popup() {
            for i in 0..MODES.len() as i32 {
                popup.set_item_checked(i, self.mode == i);
            }
        }
        self.configure_channels();
        menu.set_tooltip_text(format!("Color space · {}", MODES[self.mode as usize]).as_str());
        self.plane().set_tooltip_text(if self.mode >= 2 {
            match self.mode {
                2 => "Red × green • blue below",
                3 => "Cyan × magenta • yellow below",
                4 => "Hue × saturation • value below",
                _ => "Hue × saturation • lightness below",
            }
        } else if self.mode == 0 {
            "a* green to red · b* blue to yellow"
        } else {
            "Hue around the wheel · Chroma increases from the center"
        });

        let mut x = self.range("%XSlider");
        let mut y = self.range("%YSlider");
        x.set_block_signals(true);
        y.set_block_signals(true);

        if self.mode == 0 {
            self.label("%XName").set_text("a*");
            self.label("%YName").set_text("b*");

            x.set_min(AB_MIN as f64);
            x.set_max(AB_MAX as f64);

            y.set_min(AB_MIN as f64);
            y.set_max(AB_MAX as f64);
        } else {
            self.label("%XName").set_text("C*");
            self.label("%YName").set_text("h°");

            x.set_min(0.0);
            x.set_max(MAX_CHROMA as f64);

            y.set_min(0.0);
            y.set_max(360.0);
        }

        x.set_block_signals(false);
        y.set_block_signals(false);
        self.updating_controls = false;

        self.sync_controls();
    }

    pub(super) fn sync_controls(&self) {
        self.range("%LSlider")
            .set_value_no_signal(self.lab.x as f64);

        self.label("%LValue")
            .set_text(format!("{:.1}", self.lab.x).as_str());

        let (x, y) = if self.mode == 0 {
            (self.lab.y, self.lab.z)
        } else {
            (self.lch.y, self.lch.z)
        };

        self.range("%XSlider").set_value_no_signal(x as f64);

        self.range("%YSlider").set_value_no_signal(y as f64);

        self.label("%XValue").set_text(format!("{:.1}", x).as_str());

        let y_text = if self.mode == 0 {
            format!("{:.1}", y)
        } else {
            format!("{:.1}°", y)
        };

        self.label("%YValue").set_text(y_text.as_str());
    }

    pub(crate) fn settings(&self) -> (i32, i32) {
        (
            self.mode,
            self.base()
                .get_node_as::<OptionButton>("%HarmonyMode")
                .get_selected(),
        )
    }

    pub(crate) fn restore_settings(&mut self, color: Color, mode: i32, harmony: i32) {
        self.mode = mode;
        self.base()
            .get_node_as::<OptionButton>("%HarmonyMode")
            .select(harmony);
        self.configure_mode();
        self.set_rgb_color(color);
    }
}
