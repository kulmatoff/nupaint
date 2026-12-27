use godot::classes::control::{FocusMode, MouseFilter};
use godot::classes::{
    Button, Control, IButton, Image, ImageTexture, InputEvent, InputEventMouseButton, Label, Node,
};
use godot::global::MouseButton;
use godot::prelude::*;

#[derive(GodotClass)]
#[class(base=Button)]
pub struct PaintLayerButton {
    #[var]
    layer_index: i32,
    #[var]
    folder: bool,
    #[var]
    collapsed: bool,
    #[var]
    depth: i32,
    #[var]
    kind: GString,
    #[var]
    bypassed: bool,
    zone: i32,
    alt_click: bool,
    base: Base<Button>,
}
#[godot_api]
impl IButton for PaintLayerButton {
    fn init(base: Base<Button>) -> Self {
        Self {
            layer_index: -1,
            folder: false,
            collapsed: false,
            depth: 0,
            kind: GString::new(),
            bypassed: false,
            zone: 2,
            alt_click: false,
            base,
        }
    }
    fn gui_input(&mut self, event: Gd<InputEvent>) {
        if let Ok(e) = event.try_cast::<InputEventMouseButton>() {
            if e.is_pressed() && e.get_button_index() == MouseButton::LEFT {
                self.alt_click = e.is_alt_pressed();
            }
        }
    }
    fn get_drag_data(&mut self, _position: Vector2) -> Variant {
        let mut preview = Label::new_alloc();
        let text = self.base().get_text();
        preview.set_text(&text);
        self.base_mut().set_drag_preview(&preview);
        Vector2i::new(0x4750444c, self.layer_index).to_variant()
    }
    fn can_drop_data(&self, _position: Vector2, data: Variant) -> bool {
        layer_drag(&data).is_some_and(|i| i != self.layer_index)
    }
    fn drop_data(&mut self, pos: Vector2, data: Variant) {
        if let Some(i) = layer_drag(&data) {
            let zone = self.drop_zone(pos);
            if let Some(mut main) = self.base().find_parent("Main") {
                main.call_deferred(
                    "drop_layers",
                    &[
                        i.to_variant(),
                        self.layer_index.to_variant(),
                        zone.to_variant(),
                    ],
                );
            }
        }
        self.reset_zone();
    }

    fn draw(&mut self) {
        let size = self.base().get_size();
        let blue = Color::from_rgb(0.38, 0.80, 0.97);
        if self.zone == 0 {
            self.base_mut()
                .draw_rect_ex(Rect2::new(Vector2::ZERO, size), blue)
                .filled(false)
                .width(2.)
                .done();
        } else if self.zone.abs() == 1 {
            let y = if self.zone < 0 { 1. } else { size.y - 1. };
            self.base_mut()
                .draw_line_ex(Vector2::new(0., y), Vector2::new(size.x, y), blue)
                .width(2.)
                .done();
        }
    }
    fn process(&mut self, _delta: f64) {
        let pos = self.base().get_local_mouse_position();
        let zone = if self.base().get_viewport().is_some_and(|v| {
            v.gui_is_dragging()
                && layer_drag(&v.gui_get_drag_data()).is_some_and(|i| i != self.layer_index)
        }) && Rect2::new(Vector2::ZERO, self.base().get_size()).contains_point(pos)
        {
            self.drop_zone(pos)
        } else {
            2
        };
        if zone != self.zone {
            self.zone = zone;
            self.base_mut().queue_redraw();
        }
    }
}
impl PaintLayerButton {
    fn drop_zone(&self, pos: Vector2) -> i32 {
        let y = pos.y / self.base().get_size().y.max(1.);
        if self.folder && y > 0.22 && y < 0.78 {
            0
        } else if y < 0.5 {
            -1
        } else {
            1
        }
    }
}
#[godot_api]
impl PaintLayerButton {
    #[func]
    fn configure_row(&mut self) {
        let mut row = self.base().get_parent().unwrap();
        let compact = self.base().get_custom_minimum_size().y < 30.;
        let owner = self.to_gd();
        self.base_mut()
            .connect("pressed", &owner.callable("choose"));
        self.base_mut().call(
            "connect",
            &[
                "mouse_exited".to_variant(),
                owner.callable("reset_zone").to_variant(),
                1i32.to_variant(),
            ],
        );
        let path = match self.kind.to_string().as_str() {
            "O" => "M3 4H24V9H29V28H8V23H3ZM6 7V20H8V9H21V7ZM11 12V25H26V12Z",
            "▧" => {
                "M4 4H28V28H4ZM7 7V25H25V7ZM10 10H14V14H10ZM18 10H22V14H18ZM14 14H18V18H14ZM10 18H14V22H10ZM18 18H22V22H18Z"
            }
            "T" => "M6 6H26V12H24L23 9H18V24H21V26H11V24H14V9H9L8 12H6Z",
            "◇" => "M16 3L29 16L16 29L3 16ZM16 7L7 16L16 25L25 16Z",
            "◆" => "M16 3L29 16L16 29L3 16ZM16 11L11 16L16 21L21 16Z",
            "✦" => "M16 2Q17 15 30 16Q17 17 16 30Q15 17 2 16Q15 15 16 2Z",
            _ => "",
        };
        if !compact && !path.is_empty() {
            let mut image = Image::new_gd();
            let svg = format!(
                "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"32\" height=\"32\"><path fill=\"#e2ebf2\" fill-rule=\"evenodd\" d=\"{path}\"/></svg>"
            );
            image.load_svg_from_string(svg.as_str());
            if let Some(texture) = ImageTexture::create_from_image(&image) {
                self.base_mut().set_button_icon(&texture);
            }
        }
        if self.depth > 0 {
            let mut indent = Control::new_alloc();
            indent.set_custom_minimum_size(Vector2::new(
                (self.depth * if compact { 7 } else { 14 }).min(if compact { 32 } else { 90 })
                    as f32,
                0.,
            ));
            indent.set_mouse_filter(MouseFilter::IGNORE);
            row.add_child(&indent);
            row.move_child(&indent, 0);
        }
        if self.folder {
            let mut fold = Button::new_alloc();
            fold.set_name("Fold");
            fold.set_flat(true);
            fold.set_focus_mode(FocusMode::NONE);
            fold.set_custom_minimum_size(Vector2::new(if compact { 20. } else { 38. }, 0.));
            fold.set_text(if self.collapsed { "▸" } else { "▾" });
            fold.set_tooltip_text(if self.collapsed {
                "Expand group"
            } else {
                "Collapse group"
            });
            fold.connect("pressed", &owner.callable("toggle_folder"));
            row.add_child(&fold);
            row.move_child(&fold, if self.depth > 0 { 1 } else { 0 });
        }
    }
    #[func]
    fn choose(&mut self) {
        if let Some(mut main) = self.base().find_parent("Main") {
            main.call(
                "choose_with_alt",
                &[self.layer_index.to_variant(), self.alt_click.to_variant()],
            );
        }
    }
    #[func]
    fn toggle_folder(&mut self) {
        if let Some(mut main) = self.base().find_parent("Main") {
            main.call("fold_group", &[self.layer_index.to_variant()]);
        }
    }
    #[func]
    fn reset_zone(&mut self) {
        self.zone = 2;
        self.base_mut().queue_redraw();
    }
    #[func]
    fn add_fx(&mut self) {
        let mut fx = Button::new_alloc();
        fx.set_text("Fx");
        fx.set_flat(true);
        fx.set_focus_mode(FocusMode::NONE);
        fx.set_tooltip_text(if self.bypassed {
            "Enable shader preview"
        } else {
            "Disable shader preview"
        });
        fx.set_modulate(Color::from_rgba(
            1.,
            1.,
            1.,
            if self.bypassed { 0.4 } else { 1. },
        ));
        fx.connect("pressed", &self.to_gd().callable("toggle_fx"));
        self.base().get_parent().unwrap().add_child(&fx);
    }
    #[func]
    fn toggle_fx(&mut self) {
        if let Some(mut main) = self.base().find_parent("Main") {
            let mut canvas = main.get_node_as::<Node>("%PaintCanvas");
            canvas.call("finish_interaction", &[]);
            let mut doc = canvas
                .get("document")
                .to::<Gd<crate::paint_document::PaintDocument>>();
            doc.call("toggle_fx", &[self.layer_index.to_variant()]);
            canvas.call("reload_document", &[]);
            main.call("refresh", &[]);
        }
    }
}

fn layer_drag(data: &Variant) -> Option<i32> {
    let tag = data.try_to::<Vector2i>().ok()?;
    (tag.x == 0x4750444c && tag.y >= 0).then_some(tag.y)
}
