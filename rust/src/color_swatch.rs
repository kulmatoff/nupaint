use godot::classes::{Button, ColorRect, Control, IButton, Node, PackedScene, PopupPanel, Range};
use godot::prelude::*;

#[derive(GodotClass)]
#[class(base=Button)]
pub struct PaintColorSwatch {
    #[var]
    edit_alpha: bool,
    #[var]
    chip: Option<Gd<ColorRect>>,
    picker: Option<Gd<Node>>,
    base: Base<Button>,
}
#[godot_api]
impl IButton for PaintColorSwatch {
    fn init(base: Base<Button>) -> Self {
        Self {
            edit_alpha: true,
            chip: None,
            picker: None,
            base,
        }
    }
    fn ready(&mut self) {
        self.chip = Some(self.base().get_node_as::<ColorRect>("Chip"));
        let owner = self.to_gd();
        self.base_mut()
            .connect("pressed", &owner.callable("open_picker"));
        self.base()
            .get_node_as::<PopupPanel>("Popup")
            .connect("popup_hide", &owner.callable("close_picker"));
    }
}
#[godot_api]
impl PaintColorSwatch {
    #[signal]
    fn color_changed();
    #[func]
    fn open_picker(&mut self) {
        let mut panel = self.base().get_node_as::<PopupPanel>("Popup");
        let mut scroll = self.base().get_node_as::<Control>("Popup/Body/Scroll");
        if self.picker.is_none() {
            let mut picker =
                load::<PackedScene>("res://scenes/lab_picker.tscn").instantiate_as::<Node>();
            scroll.add_child(&picker);
            picker.connect("color_changed", &self.to_gd().callable("picked"));
            self.picker = Some(picker);
        }
        let color = self.chip.as_ref().unwrap().get_color();
        let picker = self.picker.as_mut().unwrap();
        picker.call("reload_palette", &[]);
        picker.call("set_rgb_color", &[color.to_variant()]);
        picker
            .get_node_as::<Range>("%Alpha")
            .set_visible(self.edit_alpha);
        let root = self.base().get_tree().get_root();
        let height = (root.get_size().y - 80).clamp(260, 680);
        scroll.set_custom_minimum_size(Vector2::new(312., (height - 16) as f32));
        let pos = self.base().get_global_position();
        let size = self.base().get_size();
        let mut origin = Vector2i::new((pos.x + size.x + 4.) as i32, pos.y as i32);
        if origin.x as f32 + 336. > self.base().get_viewport_rect().size.x {
            origin.x = pos.x as i32 - 340;
        }
        origin.y = (origin.y - height / 2).clamp(0, (root.get_size().y - height).max(0));
        let screen = self.base().get_screen_position();
        let anchor = Vector2i::new((screen.x - pos.x) as i32, (screen.y - pos.y) as i32);
        origin += anchor;
        if self.base().get_window().map(|w| w.instance_id()) != Some(root.instance_id()) {
            origin.x = anchor.x - 340;
        }
        let root_pos = root.get_position();
        origin.y = origin
            .y
            .clamp(root_pos.y, root_pos.y + (root.get_size().y - height).max(0));
        if panel.is_embedded() {
            origin -= root_pos;
        }
        panel.call(
            "popup",
            &[Rect2i::new(origin, Vector2i::new(336, height)).to_variant()],
        );
    }
    #[func]
    fn picked(&mut self, mut color: Color) {
        if self.base().get_node_as::<PopupPanel>("Popup").is_visible() {
            if let Some(chip) = self.chip.as_mut() {
                if !self.edit_alpha {
                    color.a = chip.get_color().a;
                }
                chip.set_color(color);
            }
            self.base_mut()
                .call_deferred("emit_signal", &["color_changed".to_variant()]);
        }
    }
    #[func]
    fn close_picker(&mut self) {
        if let Some(main) = self.base().find_parent("Main") {
            main.get_node_as::<Node>("%LabPicker")
                .call_deferred("reload_palette", &[]);
        }
    }
}
