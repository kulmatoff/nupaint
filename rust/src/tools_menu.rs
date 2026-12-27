use crate::{drag_field::DragField, paint_canvas::PaintCanvas};
use godot::classes::{
    AcceptDialog, Button, Control, IMenuButton, Label, MenuButton, Node, PopupMenu, RichTextLabel,
    VBoxContainer,
};
use godot::prelude::*;

#[derive(GodotClass)]
#[class(base=MenuButton)]
pub struct PaintToolsMenu {
    #[var]
    main: Option<Gd<Node>>,
    #[var]
    paint_canvas: Option<Gd<PaintCanvas>>,
    #[var]
    studio: Option<Gd<Node>>,
    sides: Option<Gd<PopupMenu>>,
    last_sides: i32,
    base: Base<MenuButton>,
}

#[godot_api]
impl IMenuButton for PaintToolsMenu {
    fn init(base: Base<MenuButton>) -> Self {
        Self {
            main: None,
            paint_canvas: None,
            studio: None,
            sides: None,
            last_sides: 255,
            base,
        }
    }
    fn ready(&mut self) {
        let main = self.base().get_parent().unwrap().get_parent().unwrap();
        self.paint_canvas = Some(main.get_node_as::<PaintCanvas>("%PaintCanvas"));
        self.main = Some(main);
        let owner = self.to_gd();
        let mut menu = self.base().get_popup().unwrap();
        menu.call(
            "add_check_item",
            &["Symmetry".to_variant(), 0i32.to_variant()],
        );
        menu.add_item_ex("Symmetry settings…").id(1).done();
        menu.add_separator();
        menu.call(
            "add_check_item",
            &["Tiled mode".to_variant(), 2i32.to_variant()],
        );
        let mut sides = PopupMenu::new_alloc();
        sides.set("hide_on_checkable_item_selection", &false.to_variant());
        for label in [
            "Left",
            "Right",
            "Top",
            "Bottom",
            "Top left",
            "Top right",
            "Bottom left",
            "Bottom right",
        ] {
            sides.call("add_check_item", &[label.to_variant()]);
        }
        menu.call(
            "add_submenu_node_item",
            &[
                "Tile sides".to_variant(),
                sides.to_variant(),
                3i32.to_variant(),
            ],
        );
        sides.connect("index_pressed", &owner.callable("_side"));
        self.sides = Some(sides);
        menu.connect("about_to_popup", &owner.callable("_checks"));
        menu.connect("id_pressed", &owner.callable("_action"));
        let mut help = self
            .base()
            .get_node_as::<MenuButton>("../Help")
            .get_popup()
            .unwrap();
        help.add_item("Credits");
        help.connect("id_pressed", &owner.callable("_credits"));
        self.base_mut().call_deferred("_attach_studio", &[]);
    }
}

#[godot_api]
impl PaintToolsMenu {
    #[func]
    fn _attach_studio(&mut self) {
        let node = crate::studio::PaintStudio::new_alloc().upcast::<Node>();
        self.studio = Some(node.clone());
        // Defer insertion so Studio can call back into this host without a Rust borrow conflict.
        self.base_mut()
            .call_deferred("add_child", &[node.to_variant()]);
    }
    #[func]
    fn _checks(&mut self) {
        let a = self
            .paint_canvas
            .as_ref()
            .unwrap()
            .bind()
            .symmetry_settings();
        let bits = a.at(3).to::<i32>();
        let mut menu = self.base().get_popup().unwrap();
        let symmetry = menu.get_item_index(0);
        menu.set_item_checked(symmetry, a.at(0).to::<bool>());
        let tiled = menu.get_item_index(2);
        menu.set_item_checked(tiled, bits != 0);
        if let Some(sides) = &mut self.sides {
            for i in 0..8 {
                sides.set_item_checked(i, bits & (1 << i) != 0);
            }
        }
    }
    #[func]
    fn _side(&mut self, i: i32) {
        let mut paint_canvas = self.paint_canvas.clone().unwrap();
        let bits = paint_canvas.bind().symmetry_settings().at(3).to::<i32>();
        paint_canvas.bind_mut().set_repeats(bits ^ (1 << i));
        self._checks();
    }
    #[func]
    fn _action(&mut self, id: i32) {
        let mut paint_canvas = self.paint_canvas.clone().unwrap();
        let a = paint_canvas.bind().symmetry_settings();
        match id {
            0 => paint_canvas.bind_mut().set_symmetry(
                !a.at(0).to::<bool>(),
                a.at(1).to::<Vector2>(),
                a.at(2).to::<f32>(),
            ),
            1 => self.settings(a),
            2 => {
                let bits = a.at(3).to::<i32>();
                if bits != 0 {
                    self.last_sides = bits;
                }
                paint_canvas
                    .bind_mut()
                    .set_repeats(if bits != 0 { 0 } else { self.last_sides });
            }
            _ => {}
        }
    }
    #[func]
    fn _dialog(&mut self, caption: GString, child: Gd<Control>) -> Gd<AcceptDialog> {
        let mut dialog = AcceptDialog::new_alloc();
        dialog.set_title(&caption);
        self.base_mut().add_child(&dialog);
        dialog.add_child(&child);
        let owner = self.to_gd();
        let dialog_variant = dialog.to_variant();
        dialog.call(
            "connect",
            &[
                "visibility_changed".to_variant(),
                owner
                    .callable("_dialog_visibility")
                    .bind(&[dialog_variant])
                    .to_variant(),
                1i32.to_variant(),
            ],
        );
        dialog.popup_centered();
        dialog
    }
    #[func]
    fn _dialog_visibility(&mut self, mut dialog: Gd<AcceptDialog>) {
        if !dialog.is_visible() {
            dialog.queue_free();
        }
    }
    #[func]
    fn _credits(&mut self, _id: i32) {
        let mut info = RichTextLabel::new_alloc();
        let height = self.base().get_viewport_rect().size.y;
        info.set_custom_minimum_size(Vector2::new(520., (height - 136.).clamp(80., 420.)));
        info.set("selection_enabled", &true.to_variant());
        info.set_text(include_str!("shader_credits.txt"));
        self._dialog("Credits".into(), info.upcast());
    }
    #[func]
    fn _field(
        &mut self,
        mut row: Gd<Control>,
        caption: GString,
        value: f64,
        low: f64,
        high: f64,
    ) -> Gd<DragField> {
        let mut field = DragField::new_alloc();
        field.set("caption", &caption.to_variant());
        field.set("precision", &0i32.to_variant());
        field.set("sensitivity", &1.0f64.to_variant());
        field.set_min(low);
        field.set_max(high);
        field.set_step(1.);
        field.set_value(value);
        row.add_child(&field);
        let field_height = field.get_custom_minimum_size().y;
        field.set_custom_minimum_size(Vector2::new(142., field_height));
        field
    }
    #[func]
    fn _reset_symmetry(
        &mut self,
        mut x: Gd<DragField>,
        mut y: Gd<DragField>,
        mut angle: Gd<DragField>,
        w: f64,
        h: f64,
    ) {
        x.set_value(w * 0.5);
        y.set_value(h * 0.5);
        angle.set_value(0.);
    }
    #[func]
    fn _apply_symmetry(&mut self, x: Gd<DragField>, y: Gd<DragField>, angle: Gd<DragField>) {
        self.paint_canvas.as_mut().unwrap().bind_mut().set_symmetry(
            true,
            Vector2::new(x.get_value() as f32, y.get_value() as f32),
            angle.get_value() as f32,
        );
    }
}
impl PaintToolsMenu {
    fn settings(&mut self, a: Array<Variant>) {
        let mut body = VBoxContainer::new_alloc();
        let mut label = Label::new_alloc();
        label.set_text(
            "Drag the center to move or the end to rotate.\nHold Shift to snap to 15° increments.",
        );
        body.add_child(&label);
        let doc = self.paint_canvas.as_ref().unwrap().bind().document.clone();
        let (w, h) = {
            let d = doc.bind();
            (d.document_width() as f64, d.document_height() as f64)
        };
        let center = a.at(1).to::<Vector2>();
        let x = self._field(
            body.clone().upcast(),
            "Center X".into(),
            center.x as f64,
            0.,
            w,
        );
        let y = self._field(
            body.clone().upcast(),
            "Center Y".into(),
            center.y as f64,
            0.,
            h,
        );
        let angle = self._field(
            body.clone().upcast(),
            "Angle".into(),
            a.at(2).to::<f32>() as f64,
            -360.,
            360.,
        );
        let mut reset = Button::new_alloc();
        reset.set_text("Reset to center");
        let owner = self.to_gd();
        let args = [x.to_variant(), y.to_variant(), angle.to_variant()];
        reset.connect(
            "pressed",
            &owner.callable("_reset_symmetry").bind(&[
                args[0].clone(),
                args[1].clone(),
                args[2].clone(),
                w.to_variant(),
                h.to_variant(),
            ]),
        );
        body.add_child(&reset);
        let mut dialog = self._dialog("Symmetry".into(), body.upcast());
        dialog.connect("confirmed", &owner.callable("_apply_symmetry").bind(&args));
    }
}
