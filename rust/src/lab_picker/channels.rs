use super::*;
use ::palette::{FromColor, Hsl, Hsv, Srgb};

const FIELDS: [&str; 4] = [
    "Channels/First",
    "Channels/Second",
    "Channels/Third",
    "Channels/Fourth",
];

pub(super) fn components(mode: i32, c: Color) -> [f32; 4] {
    let rgb = Srgb::new(c.r, c.g, c.b);
    match mode {
        2 => [c.r * 255., c.g * 255., c.b * 255., 0.],
        3 => {
            // Generic CMYK with maximum black generation, without a printer profile.
            let max = c.r.max(c.g).max(c.b);
            if max == 0. {
                return [0., 0., 0., 100.];
            }
            [
                100. * (1. - c.r / max),
                100. * (1. - c.g / max),
                100. * (1. - c.b / max),
                100. * (1. - max),
            ]
        }
        4 => {
            let h = Hsv::from_color(rgb);
            [
                h.hue.into_positive_degrees(),
                h.saturation * 100.,
                h.value * 100.,
                0.,
            ]
        }
        _ => {
            let h = Hsl::from_color(rgb);
            [
                h.hue.into_positive_degrees(),
                h.saturation * 100.,
                h.lightness * 100.,
                0.,
            ]
        }
    }
}
pub(super) fn to_rgb(mode: i32, [a, b, c, k]: [f32; 4]) -> Color {
    let rgb: Srgb = match mode {
        2 => Srgb::new(a / 255., b / 255., c / 255.),
        3 => {
            let scale = 1. - k / 100.;
            Srgb::new(
                (1. - a / 100.) * scale,
                (1. - b / 100.) * scale,
                (1. - c / 100.) * scale,
            )
        }
        4 => Srgb::from_color(Hsv::new(a, b / 100., c / 100.)),
        _ => Srgb::from_color(Hsl::new(a, b / 100., c / 100.)),
    };
    Color::from_rgb(rgb.red, rgb.green, rgb.blue)
}

#[godot_api(secondary)]
impl LabPicker {
    pub(super) fn setup_channels(&self) {
        for path in FIELDS {
            self.range(path)
                .connect("value_changed", &self.to_gd().callable("change_channel"));
        }
    }
    pub(crate) fn channel_visibility(&self, compact: bool) {
        self.base()
            .get_node_as::<Control>("LRow")
            .set_visible(compact || self.mode < 2);
        self.label("LightnessLabel").set_text(match self.mode {
            2 => "Blue",
            3 => "Yellow",
            4 => "Value",
            _ => "Lightness",
        });
        for name in ["XRow", "YRow"] {
            self.base()
                .get_node_as::<Control>(name)
                .set_visible(!compact && self.mode < 2);
        }
        self.base()
            .get_node_as::<Control>("Channels")
            .set_visible(!compact && self.mode >= 2);
    }
    pub(super) fn configure_channels(&self) {
        self.channel_visibility(!self.base().get_node_as::<Control>("Options").is_visible());
        let names = match self.mode {
            2 => ["Red", "Green", "Blue", ""],
            3 => ["Cyan", "Magenta", "Yellow", "Black"],
            4 => ["Hue", "Saturation", "Value", ""],
            5 => ["Hue", "Saturation", "Lightness", ""],
            _ => return,
        };
        for (path, name) in FIELDS.into_iter().zip(names) {
            let mut field = self.range(path);
            field.set_visible(!name.is_empty());
            let (max, suffix, precision) = if self.mode == 2 {
                (255., "", 0)
            } else if name == "Hue" {
                (360., "°", 1)
            } else {
                (100., "%", 1)
            };
            field.set_block_signals(true);
            field.set_max(max);
            field.set_step(if precision == 0 { 1. } else { 0.1 });
            field.set("caption", &name.to_variant());
            field.set("suffix", &suffix.to_variant());
            field.set("precision", &precision.to_variant());
            field.set_block_signals(false);
            field.queue_redraw();
        }
    }
    pub(super) fn sync_channels(&self) {
        if self.mode >= 2 && !self.updating_controls {
            for (path, v) in FIELDS
                .into_iter()
                .zip(components(self.mode, self.selected_color))
            {
                self.range(path).set_value_no_signal(v as f64);
            }
        }
    }
    #[func]
    fn change_channel(&mut self, _value: f64) {
        if self.mode < 2 || !self.can_update() {
            return;
        }
        let values = FIELDS.map(|path| self.range(path).get_value() as f32);
        // Preserve the entered hue on gray and the chosen black separation in CMYK.
        self.updating_controls = true;
        self.set_rgb_color(Color {
            a: self.selected_color.a,
            ..to_rgb(self.mode, values)
        });
        self.updating_controls = false;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn color_channels_round_trip() {
        for m in 2..=5 {
            for color in [
                Color::BLACK,
                Color::WHITE,
                Color::from_rgb(0.17, 0.81, 0.46),
                Color::from_rgb(1., 0., 0.),
            ] {
                let c = to_rgb(m, components(m, color));
                assert!(
                    (c.r - color.r).abs() + (c.g - color.g).abs() + (c.b - color.b).abs() < 0.0001
                );
            }
        }
    }
}
