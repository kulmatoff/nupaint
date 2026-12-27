use godot::classes::{
    Button, Control, DisplayServer, IButton, Input, InputEvent, InputEventKey,
    InputEventMouseButton, Label, PanelContainer, Popup, TextureRect,
};
use godot::global::{Key, MouseButton};
use godot::prelude::*;

#[derive(GodotClass)]
#[class(base=Button)]
pub struct PaintEyedropper {
    dragging: bool,
    sampled: bool,
    capture: Option<Gd<Popup>>,
    base: Base<Button>,
}
#[godot_api]
impl IButton for PaintEyedropper {
    fn init(base: Base<Button>) -> Self {
        Self {
            dragging: false,
            sampled: false,
            capture: None,
            base,
        }
    }
    fn ready(&mut self) {
        let owner = self.to_gd();
        self.base_mut()
            .set_tooltip_text("Click, then click a canvas color · Esc cancels · You can also drag");
        self.base_mut()
            .connect("button_down", &owner.callable("begin_sample"));
        self.base_mut()
            .connect("button_up", &owner.callable("end_sample"));
    }
    fn process(&mut self, _: f64) {
        if self.dragging {
            if Input::singleton().is_mouse_button_pressed(MouseButton::LEFT) {
                self.sample();
            } else {
                self.end_sample();
            }
        }
    }
    fn draw(&mut self) {
        let c = self.base().get_size() * 0.5;
        let ink = self.base().get_theme_color("font_color");
        for (a, b, w) in [
            (Vector2::new(-7., 7.), Vector2::new(5., -5.), 2.),
            (Vector2::new(2., -2.), Vector2::new(7., -7.), 5.),
            (Vector2::new(-1., -7.), Vector2::new(7., 1.), 2.),
        ] {
            self.base_mut()
                .draw_line_ex(c + a, c + b, ink)
                .width(w)
                .antialiased(true)
                .done();
        }
    }
}
#[godot_api]
impl PaintEyedropper {
    #[func]
    fn begin_sample(&mut self) {
        self.dragging = true;
        self.sampled = false;
    }
    #[func]
    fn end_sample(&mut self) {
        if !self.dragging {
            return;
        }
        self.dragging = false;
        self.sample();
        if !self.sampled {
            self.base_mut().call_deferred("arm_sample", &[]);
        }
    }
    fn canvas_node(&self) -> Option<Gd<Control>> {
        Some(
            self.base()
                .find_parent("Main")?
                .get_node_as::<Control>("%PaintCanvas"),
        )
    }
    fn pick(&mut self, point: Vector2) {
        let Some(mut canvas) = self.canvas_node() else {
            return;
        };
        let color = canvas
            .call("sample_color", &[point.to_variant()])
            .to::<Color>();
        if color.a <= 0. {
            return;
        }
        self.sampled = true;
        let Some(mut picker) = self.base().get_parent().and_then(|p| p.get_parent()) else {
            return;
        };
        if picker.call("get_selected_color", &[]).to::<Color>() != color {
            picker.call_deferred("set_rgb_color", &[color.to_variant()]);
        }
    }
    fn sample(&mut self) {
        let Some(canvas) = self.canvas_node() else {
            return;
        };
        let mouse = DisplayServer::singleton().mouse_get_position();
        let pos = Vector2::new(mouse.x as f32, mouse.y as f32);
        let mut own = self.to_gd().upcast::<Control>();
        let transform = own.call("get_screen_transform", &[]).to::<Transform2D>();
        if inside(transform.affine_inverse() * pos, own.get_size()) {
            return;
        }
        if let (Some(window), Some(main_window)) = (own.get_window(), canvas.get_window()) {
            if window.instance_id() != main_window.instance_id()
                && inside(
                    Vector2::new(
                        (mouse.x - window.get_position().x) as f32,
                        (mouse.y - window.get_position().y) as f32,
                    ),
                    Vector2::new(window.get_size().x as f32, window.get_size().y as f32),
                )
            {
                return;
            }
        }
        let mut canvas = canvas;
        let t = canvas.call("get_screen_transform", &[]).to::<Transform2D>();
        self.pick(t.affine_inverse() * pos);
    }
    #[func]
    fn arm_sample(&mut self) {
        if !self.base().is_visible_in_tree() || self.capture.is_some() {
            return;
        }
        let root = self.base().get_tree().get_root();
        let mut popup = Popup::new_alloc();
        let mut preview = TextureRect::new_alloc();
        preview.set("expand_mode", &1i32.to_variant());
        preview.set("texture", &root.get_texture().to_variant());
        preview.set("mouse_default_cursor_shape", &3i32.to_variant());
        let mut panel = PanelContainer::new_alloc();
        panel.set_position(Vector2::new(12., 8.));
        panel.set("mouse_filter", &2i32.to_variant());
        let mut label = Label::new_alloc();
        label.set_text("  Click a canvas color   ·   Esc to cancel  ");
        panel.add_child(&label);
        preview.add_child(&panel);
        popup.add_child(&preview);
        preview.call("set_anchors_and_offsets_preset", &[15i32.to_variant()]);
        let owner = self.to_gd();
        popup.connect("popup_hide", &owner.callable("release_capture"));
        popup.connect("window_input", &owner.callable("capture_input"));
        self.base_mut().add_child(&popup);
        let origin = if popup.is_embedded() {
            Vector2i::ZERO
        } else {
            root.get_position()
        };
        self.capture = Some(popup.clone());
        popup.call(
            "popup",
            &[Rect2i::new(origin, root.get_size()).to_variant()],
        );
        popup.set_size(root.get_size());
    }
    #[func]
    fn release_capture(&mut self) {
        if let Some(mut p) = self.capture.take() {
            p.queue_free();
        }
    }
    #[func]
    fn capture_input(&mut self, event: Gd<InputEvent>) {
        let Some(mut popup) = self.capture.clone() else {
            return;
        };
        if let Ok(key) = event.clone().try_cast::<InputEventKey>() {
            if key.is_pressed() && key.get_keycode() == Key::ESCAPE {
                popup.call_deferred("hide", &[]);
            }
        } else if let Ok(button) = event.try_cast::<InputEventMouseButton>() {
            if !button.is_pressed() {
                return;
            }
            if button.get_button_index() == MouseButton::RIGHT {
                popup.call_deferred("hide", &[]);
            } else if button.get_button_index() == MouseButton::LEFT {
                let root = self.base().get_tree().get_root();
                let size = popup.get_size();
                let pos = button.get_position() * root.get_visible_rect().size
                    / Vector2::new(size.x as f32, size.y as f32);
                if let Some(mut canvas) = self.canvas_node() {
                    let t = canvas
                        .call("get_global_transform_with_canvas", &[])
                        .to::<Transform2D>();
                    self.pick(t.affine_inverse() * pos);
                    if self.sampled {
                        popup.call_deferred("hide", &[]);
                    }
                }
            }
        }
    }
}
fn inside(p: Vector2, s: Vector2) -> bool {
    p.x >= 0. && p.y >= 0. && p.x < s.x && p.y < s.y
}
