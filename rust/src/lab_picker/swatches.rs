use super::*;

impl LabPicker {
    pub(super) fn make_swatch(color: Color, minimum_size: Vector2) -> Gd<Button> {
        let mut button = Button::new_alloc();

        button.set_custom_minimum_size(minimum_size);
        button.set_focus_mode(FocusMode::NONE);

        button.set_tooltip_text(Self::hex(color).as_str());

        for (name, border, width) in [
            ("normal", Color::from_rgba(1.0, 1.0, 1.0, 0.15), 1),
            ("hover", Color::WHITE, 2),
            ("pressed", Color::BLACK, 2),
        ] {
            let mut style = StyleBoxFlat::new_gd();

            style.set_bg_color(color);
            style.set_corner_radius_all(3);
            style.set_border_width_all(width);
            style.set_border_color(border);

            button.add_theme_stylebox_override(name, &style);
        }

        button
    }

    pub(super) fn clear_container(container: &mut Gd<Container>) {
        let children = container.get_children();

        for mut child in children.iter_shared() {
            container.remove_child(&child);
            child.queue_free();
        }
    }

    pub(super) fn is_right_press(event: Gd<InputEvent>) -> bool {
        event
            .try_cast::<InputEventMouseButton>()
            .map(|button| button.is_pressed() && button.get_button_index() == MouseButton::RIGHT)
            .unwrap_or(false)
    }

    pub(super) fn hex(color: Color) -> String {
        let byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;

        format!(
            "#{:02X}{:02X}{:02X}{}",
            byte(color.r),
            byte(color.g),
            byte(color.b),
            if byte(color.a) == 255 {
                String::new()
            } else {
                format!("{:02X}", byte(color.a))
            },
        )
    }
}
