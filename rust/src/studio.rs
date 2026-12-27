use crate::{
    api_images::PaintApiImages, drag_field::DragField, paint_canvas::PaintCanvas,
    tools_menu::PaintToolsMenu,
};
use godot::classes::{
    AcceptDialog, Button, CheckBox, Control, HBoxContainer, INode, Image, ImageTexture, Label,
    MenuButton, Node, PanelContainer, PopupMenu, VBoxContainer,
};
use godot::prelude::*;

#[derive(GodotClass)]
#[class(base=Node)]
pub struct PaintStudio {
    #[var]
    host: Option<Gd<PaintToolsMenu>>,
    #[var]
    main: Option<Gd<Node>>,
    #[var]
    canvas: Option<Gd<PaintCanvas>>,
    #[var]
    artwork: Option<Gd<Node>>,
    api: Option<Gd<PaintApiImages>>,
    pixel: bool,
    grid: Vector2i,
    base: Base<Node>,
}

#[godot_api]
impl INode for PaintStudio {
    fn init(base: Base<Node>) -> Self {
        Self {
            host: None,
            main: None,
            canvas: None,
            artwork: None,
            api: None,
            pixel: false,
            grid: Vector2i::ZERO,
            base,
        }
    }
    fn ready(&mut self) {
        let host = self.base().get_parent().unwrap().cast::<PaintToolsMenu>();
        let bar = host.get_parent().unwrap();
        let main = bar.get_parent().unwrap();
        let canvas = main.get_node_as::<PaintCanvas>("%PaintCanvas");
        self.host = Some(host);
        self.main = Some(main.clone());
        self.canvas = Some(canvas.clone());
        let owner = self.to_gd();
        let mut bar = bar;
        let image = menu(
            &mut bar,
            "Image",
            &[
                "Image size…",
                "Canvas size…",
                "Flip horizontal",
                "Flip vertical",
                "Rotate 90° CW",
                "Rotate 90° CCW",
                "Rotate 180°",
            ],
            owner.callable("_image"),
        );
        bar.move_child(&image, 1);
        let view = menu(&mut bar, "View", &[], owner.callable("_view"));
        bar.move_child(&view, 2);
        let mut selection = MenuButton::new_alloc();
        selection.set_name("SelectionMenu");
        selection.set_text("Selection ▾");
        selection.set("flat", &false.to_variant());
        selection.set("focus_mode", &0i32.to_variant());
        selection.call(
            "add_theme_font_size_override",
            &["font_size".to_variant(), 13i32.to_variant()],
        );
        bar.add_child(&selection);
        bar.move_child(&selection, 3);
        let mut commands = selection.get_popup().unwrap();
        for (id, text) in [
            (30, "Select All    Ctrl+A"),
            (31, "Deselect    Ctrl+D"),
            (32, "Invert    Ctrl+Shift+I"),
            (36, "Expand…"),
            (37, "Shrink…"),
            (38, "Border…"),
            (39, "Smooth…"),
            (33, "Layer via Copy    Ctrl+J"),
            (35, "Layer via Cut    Ctrl+Shift+J"),
            (34, "Clear Selected Pixels    Delete"),
        ] {
            if matches!(id, 36 | 33) {
                commands.add_separator();
            }
            commands.add_item_ex(text).id(id).done();
        }
        let commands_arg = commands.to_variant();
        commands.connect(
            "about_to_popup",
            &owner.callable("_selection_check").bind(&[commands_arg]),
        );
        commands.connect("id_pressed", &owner.callable("_selection_action"));
        let mut popup = view.get_popup().unwrap();
        let mut sub = PopupMenu::new_alloc();
        sub.add_item("Grid settings…");
        sub.add_item("Hide grid");
        sub.connect("index_pressed", &owner.callable("_grid"));
        popup.call(
            "add_submenu_node_item",
            &["Grid".to_variant(), sub.to_variant()],
        );
        popup.call("add_check_item", &["Optimize for Pixel Art".to_variant()]);
        let callback = owner.callable("_view_check").bind(&[popup.to_variant()]);
        popup.connect("about_to_popup", &callback);
        let mut file = main
            .get_node_as::<MenuButton>("%FileMenu")
            .get_popup()
            .unwrap();
        let png = file.get_item_index(1);
        if png >= 0 {
            file.remove_item(png);
            if png > 0 {
                file.remove_item(png - 1);
            }
        }
        let mut tools_menu = main
            .get_node_as::<MenuButton>("ProjectBar/ToolsMenu")
            .get_popup()
            .unwrap();
        tools_menu.add_separator();
        tools_menu.add_item_ex("Image API…").id(71).done();
        let api = PaintApiImages::new_alloc();
        self.api = Some(api.clone());
        self.base_mut()
            .call_deferred("add_child", &[api.to_variant()]);
        tools_menu.connect("id_pressed", &owner.callable("_api"));
        let mut checkpoints = PopupMenu::new_alloc();
        for label in ["Create checkpoint", "Compare…", "Restore checkpoint"] {
            checkpoints.add_item(label);
        }
        file.call(
            "add_submenu_node_item",
            &[
                "Checkpoint".to_variant(),
                checkpoints.to_variant(),
                72i32.to_variant(),
            ],
        );
        checkpoints.connect("index_pressed", &owner.callable("_checkpoint"));
        file.add_separator();
        let mut export = PopupMenu::new_alloc();
        for item in [
            "PNG    Ctrl+Alt+S",
            "PNG sequence…",
            "GIF…",
            "MP4…",
            "WebM…",
            "Sprite sheet (PNG)…",
        ] {
            export.add_item(item);
        }
        export.connect(
            "index_pressed",
            &main.get_node_as::<Node>("%Timeline").callable("export_as"),
        );
        file.call(
            "add_submenu_node_item",
            &[
                "Export as…".to_variant(),
                export.to_variant(),
                73i32.to_variant(),
            ],
        );
        file.add_separator();
        file.add_item_ex("Close Project").id(6).done();
        let art = load::<godot::classes::PackedScene>("res://scenes/artwork.tscn")
            .instantiate()
            .unwrap();
        let mut tools = main.get_node_as::<Node>("Tools");
        menu(
            &mut tools,
            "Rect",
            &["Rectangle", "Oval", "Line", "Polygon"],
            art.callable("start"),
        )
        .set_name("ShapeTool");
        button(
            &mut tools,
            "Text",
            art.callable("start").bind(&[4i32.to_variant()]),
        )
        .set_name("TextTool");
        self.artwork = Some(art.clone());
        self.base_mut()
            .call_deferred("add_child", &[art.to_variant()]);
        let mut column = main.get_node_as::<Node>("Sidebar/Column");
        let mut card = PanelContainer::new_alloc();
        let style = main
            .get_node_as::<Control>("%ColorCard")
            .call("get_theme_stylebox", &["panel".to_variant()]);
        card.call(
            "add_theme_stylebox_override",
            &["panel".to_variant(), style],
        );
        column.add_child(&card);
        column.move_child(&card, 0);
        let mut v = VBoxContainer::new_alloc();
        card.add_child(&v);
        let row = HBoxContainer::new_alloc();
        v.add_child(&row);
        let mut preset = godot::classes::OptionButton::new_alloc();
        preset.set_name("BrushTips");
        preset.set("focus_mode", &0i32.to_variant());
        preset.set_tooltip_text("Pencil draws textured graphite. Use Pixel Pencil for solid, pixel-aligned marks. Pressure Ink gets thinner as you move faster.\nWhile drawing with Pressure Ink, hold Shift for thin or Ctrl for thick.");
        for (tip, name) in crate::stroke::TIPS {
            let bytes = tip.preview();
            let image = Image::create_from_data(
                84,
                24,
                false,
                godot::classes::image::Format::RGBA8,
                &PackedByteArray::from(bytes.as_slice()),
            )
            .unwrap();
            let icon = ImageTexture::create_from_image(&image).unwrap();
            preset.add_icon_item(&icon, *name);
        }
        v.add_child(&preset);
        let mut minimum = self.field(v.clone().upcast(), "Min width %", 22., 12., 100.);
        minimum.set_visible(false);
        minimum.set_tooltip_text("Percentage of brush diameter at high speed. While drawing, hold Shift for minimum width or Ctrl for full width.");
        minimum.connect("value_changed", &owner.callable("_ink_min"));
        let smooth = self.field(v.upcast(), "Smoothing", 0., 0., 95.);
        let mut brush = Button::new_alloc();
        let mut pencil = Button::new_alloc();
        for (b, caption) in [(&mut brush, "Brush"), (&mut pencil, "Pixel Pencil")] {
            b.set_text(caption);
            b.set("size_flags_horizontal", &3i32.to_variant());
            b.set("toggle_mode", &true.to_variant());
            b.set("focus_mode", &0i32.to_variant());
        }
        let mut row = row;
        row.add_child(&brush);
        row.add_child(&pencil);
        let args = [
            brush.to_variant(),
            pencil.to_variant(),
            smooth.to_variant(),
            minimum.to_variant(),
        ];
        preset.connect("item_selected", &owner.callable("_tip").bind(&args));
        for (b, is_pencil) in [(&mut brush, false), (&mut pencil, true)] {
            let mut a = vec![is_pencil.to_variant()];
            a.extend(args.clone());
            b.connect("pressed", &owner.callable("_brush").bind(&a));
        }
        brush.set("button_pressed", &true.to_variant());
        let mut smooth = smooth;
        smooth.connect(
            "value_changed",
            &owner.callable("_smooth").bind(&[pencil.to_variant()]),
        );
        let mut fold = main.get_node_as::<Button>("%FoldSidebar");
        fold.connect(
            "pressed",
            &owner.callable("_fold").bind(&[card.to_variant()]),
        );
    }
}

fn menu(
    parent: &mut Gd<Node>,
    caption: &str,
    items: &[&str],
    callback: Callable,
) -> Gd<MenuButton> {
    let mut m = MenuButton::new_alloc();
    m.set_text(&format!("{caption} ▾"));
    m.set("flat", &false.to_variant());
    m.set("focus_mode", &0i32.to_variant());
    m.call(
        "add_theme_font_size_override",
        &["font_size".to_variant(), 13i32.to_variant()],
    );
    parent.add_child(&m);
    let mut p = m.get_popup().unwrap();
    for item in items {
        p.add_item(*item);
    }
    p.connect("index_pressed", &callback);
    m
}
fn button(parent: &mut Gd<Node>, caption: &str, callback: Callable) -> Gd<Button> {
    let mut b = Button::new_alloc();
    b.set_text(caption);
    b.set("focus_mode", &0i32.to_variant());
    b.connect("pressed", &callback);
    parent.add_child(&b);
    b
}

impl PaintStudio {
    fn doc(&self) -> Gd<crate::paint_document::PaintDocument> {
        self.canvas.as_ref().unwrap().bind().document.clone()
    }
    fn field(
        &self,
        parent: Gd<Control>,
        caption: &str,
        value: f64,
        low: f64,
        high: f64,
    ) -> Gd<DragField> {
        self.host
            .clone()
            .unwrap()
            .call(
                "_field",
                &[
                    parent.to_variant(),
                    caption.to_variant(),
                    value.to_variant(),
                    low.to_variant(),
                    high.to_variant(),
                ],
            )
            .to()
    }
    fn dialog(&self, caption: &str, child: Gd<Control>) -> Gd<AcceptDialog> {
        self.host
            .clone()
            .unwrap()
            .call("_dialog", &[caption.to_variant(), child.to_variant()])
            .to()
    }
    fn apply_grid(&mut self) {
        self.canvas.clone().unwrap().call(
            "grid_options",
            &[self.grid.to_variant(), self.pixel.to_variant()],
        );
    }
    fn resize(&mut self, id: i32, size: Vector2i, offset: Vector2i) {
        if !(1..=8192).contains(&size.x) || !(1..=8192).contains(&size.y) {
            return;
        }
        let mut d = self.doc();
        let args = [id.to_variant(), size.to_variant(), offset.to_variant()];

        d.call("image_operation", &args);
        self.refresh();
    }
}

#[godot_api]
impl PaintStudio {
    #[func]
    fn button(&self, mut parent: Gd<Node>, caption: GString, action: Callable) -> Gd<Button> {
        button(&mut parent, &caption.to_string(), action)
    }
    #[func]
    fn dimensions(&self) -> Vector2i {
        let mut d = self.doc();
        Vector2i::new(
            d.call("document_width", &[]).to(),
            d.call("document_height", &[]).to(),
        )
    }
    #[func]
    fn refresh(&mut self) {
        self.canvas.clone().unwrap().call("reload_document", &[]);
        self.main.clone().unwrap().call("refresh", &[]);
    }

    #[func]
    fn _api(&mut self, id: i32) {
        if id != 71 {
            return;
        }
        if let Some(a) = &mut self.api {
            a.call_deferred("open", &[true.to_variant()]);
        }
    }
    #[func]
    fn _view_check(&self, mut popup: Gd<PopupMenu>) {
        popup.set_item_checked(1, self.pixel);
    }
    #[func]
    fn _view(&mut self, id: i32) {
        if id == 1 {
            self.pixel = !self.pixel;
            self.apply_grid();
        }
    }
    #[func]
    fn _grid(&mut self, id: i32) {
        if id != 0 {
            self.grid = Vector2i::ZERO;
            self.apply_grid();
            return;
        }
        let v = VBoxContainer::new_alloc();
        let w = self.field(
            v.clone().upcast(),
            "Cell width",
            if self.grid.x == 0 {
                16.
            } else {
                self.grid.x as f64
            },
            1.,
            8192.,
        );
        let h = self.field(
            v.clone().upcast(),
            "Cell height",
            if self.grid.y == 0 {
                16.
            } else {
                self.grid.y as f64
            },
            1.,
            8192.,
        );
        let mut dialog = self.dialog("Grid settings", v.upcast());
        dialog.connect(
            "confirmed",
            &self
                .to_gd()
                .callable("_grid_confirm")
                .bind(&[w.to_variant(), h.to_variant()]),
        );
    }
    #[func]
    fn _selection_check(&self, mut popup: Gd<PopupMenu>) {
        let empty = !self.canvas.as_ref().unwrap().bind().has_selection();
        for id in [31, 33, 34, 35, 36, 37, 38, 39] {
            let index = popup.get_item_index(id);
            popup.set_item_disabled(index, empty);
        }
    }
    #[func]
    fn _selection_action(&mut self, id: i32) {
        if id == 35 {
            self.canvas
                .as_mut()
                .unwrap()
                .bind_mut()
                .transfer_selected_pixels(true);
            return;
        }
        let title = match id {
            36 => "Expand Selection",
            37 => "Shrink Selection",
            38 => "Selection Border",
            39 => "Smooth Selection",
            _ => {
                self.main
                    .as_mut()
                    .unwrap()
                    .call("select_tool", &[id.to_variant()]);
                return;
            }
        };
        self.canvas
            .as_mut()
            .unwrap()
            .bind_mut()
            .finish_interaction();
        let v = VBoxContainer::new_alloc();
        let field = self.field(
            v.clone().upcast(),
            if id == 38 {
                "Width (px)"
            } else {
                "Radius (px)"
            },
            1.,
            1.,
            8192.,
        );
        let mut dialog = self.dialog(title, v.upcast());
        dialog.call("add_cancel_button", &["Cancel".to_variant()]);
        dialog.connect(
            "confirmed",
            &self
                .to_gd()
                .callable("_modify_selection")
                .bind(&[id.to_variant(), field.to_variant()]),
        );
    }
    #[func]
    fn _modify_selection(&mut self, id: i32, field: Gd<DragField>) {
        self.canvas
            .as_mut()
            .unwrap()
            .bind_mut()
            .modify_selection(id, field.get_value() as usize);
    }
    #[func]
    fn _grid_confirm(&mut self, w: Gd<DragField>, h: Gd<DragField>) {
        self.grid = Vector2i::new(w.get_value() as i32, h.get_value() as i32);
        self.apply_grid();
    }
    #[func]
    fn _ink_min(&mut self, value: f64) {
        self.canvas.as_mut().unwrap().bind_mut().ink_min = value as f32 / 100.;
    }
    #[func]
    fn _tip(
        &mut self,
        index: i32,
        brush: Gd<Button>,
        pencil: Gd<Button>,
        smooth: Gd<DragField>,
        minimum: Gd<DragField>,
    ) {
        let tip = crate::stroke::TIPS
            .get(index as usize)
            .map(|(t, _)| t.clone())
            .or_else(|| {
                let i = (index as usize).checked_sub(crate::stroke::TIPS.len())?;
                self.canvas.as_ref()?.bind().pack_tips.get(i).cloned()
            });
        if let Some(tip) = tip {
            self.canvas.as_mut().unwrap().bind_mut().tip = tip;
            self._brush(false, brush, pencil, smooth, minimum);
        }
    }
    #[func]
    fn _brush(
        &mut self,
        p: bool,
        mut brush: Gd<Button>,
        mut pencil: Gd<Button>,
        smooth: Gd<DragField>,
        mut minimum: Gd<DragField>,
    ) {
        minimum.set_visible(
            !p && self.canvas.as_ref().unwrap().bind().tip == crate::stroke::Tip::PressureInk,
        );
        brush.call("set_pressed_no_signal", &[(!p).to_variant()]);
        pencil.call("set_pressed_no_signal", &[p.to_variant()]);
        self.main
            .clone()
            .unwrap()
            .call("select_tool", &[0i32.to_variant()]);
        self.canvas.clone().unwrap().call(
            "brush_options",
            &[p.to_variant(), (smooth.get_value() / 100.).to_variant()],
        );
    }
    #[func]
    fn _smooth(&mut self, v: f64, pencil: Gd<Button>) {
        self.canvas.clone().unwrap().call(
            "brush_options",
            &[pencil.get("button_pressed"), (v / 100.).to_variant()],
        );
    }
    #[func]
    fn _fold(&self, mut card: Gd<PanelContainer>) {
        card.set_visible(
            self.main
                .as_ref()
                .unwrap()
                .get_node_as::<Control>("%AddLayer")
                .is_visible(),
        );
    }

    #[func]
    fn _image(&mut self, id: i32) {
        self.canvas.clone().unwrap().call("finish_interaction", &[]);
        let size = self.dimensions();

        if id >= 2 {
            self.resize(
                id,
                if id == 4 || id == 5 {
                    Vector2i::new(size.y, size.x)
                } else {
                    size
                },
                Vector2i::ZERO,
            );
            return;
        }
        let mut v = VBoxContainer::new_alloc();
        if id == 0 {
            let mut w = self.field(v.clone().upcast(), "Width", size.x as f64, 1., 8192.);
            let mut h = self.field(v.clone().upcast(), "Height", size.y as f64, 1., 8192.);
            let mut lock = CheckBox::new_alloc();
            lock.set_text("Lock proportions");
            lock.set("button_pressed", &true.to_variant());
            v.add_child(&lock);
            let owner = self.to_gd();
            w.connect(
                "value_changed",
                &owner.callable("_ratio").bind(&[
                    h.to_variant(),
                    lock.to_variant(),
                    (size.y as f64 / size.x as f64).to_variant(),
                ]),
            );
            h.connect(
                "value_changed",
                &owner.callable("_ratio").bind(&[
                    w.to_variant(),
                    lock.to_variant(),
                    (size.x as f64 / size.y as f64).to_variant(),
                ]),
            );
            let mut dialog = self.dialog("Image size", v.upcast());
            dialog.connect(
                "confirmed",
                &owner
                    .callable("_size_confirm")
                    .bind(&[w.to_variant(), h.to_variant()]),
            );
        } else {
            let mut preview = Control::new_alloc();
            let height = self.base().get_tree().get_root().get_size().y as f32;
            preview.set_custom_minimum_size(Vector2::new(340., (height - 340.).clamp(48., 180.)));
            v.add_child(&preview);
            let status = Label::new_alloc();
            v.add_child(&status);
            let mut fields: Vec<Gd<DragField>> = ["Left", "Right", "Top", "Bottom"]
                .iter()
                .map(|s| self.field(v.clone().upcast(), s, 0., -8191., 8191.))
                .collect();
            let mut centered = CheckBox::new_alloc();
            centered.set_text("Centered");
            centered.set("button_pressed", &true.to_variant());
            v.add_child(&centered);
            v.move_child(&centered, 0);
            let w = self.field(v.clone().upcast(), "Width", size.x as f64, 1., 8192.);
            let h = self.field(v.clone().upcast(), "Height", size.y as f64, 1., 8192.);
            for field in &mut fields {
                field.hide();
            }
            let mut mode_args: Vec<Variant> = fields.iter().map(|f| f.to_variant()).collect();
            mode_args.extend([w.to_variant(), h.to_variant(), preview.to_variant()]);
            centered.connect(
                "toggled",
                &self.to_gd().callable("_canvas_mode").bind(&mode_args),
            );
            let mut dialog = self.dialog("Canvas size", v.upcast());
            let mut args: Vec<Variant> = fields.iter().map(|f| f.to_variant()).collect();
            args.extend([
                size.to_variant(),
                centered.to_variant(),
                w.to_variant(),
                h.to_variant(),
            ]);
            dialog.connect(
                "confirmed",
                &self.to_gd().callable("_canvas_confirm").bind(&args),
            );
            let mut d = self.doc();
            let bytes: PackedByteArray = d.call("flatten", &[]).to();
            let texture = texture(size, bytes);
            args.extend([
                preview.to_variant(),
                status.to_variant(),
                dialog.to_variant(),
                texture.to_variant(),
            ]);
            preview.connect(
                "draw",
                &self.to_gd().callable("_canvas_preview").bind(&args),
            );
            for mut f in fields.into_iter().chain([w, h]) {
                f.connect(
                    "value_changed",
                    &self
                        .to_gd()
                        .callable("_redraw")
                        .bind(&[preview.to_variant()]),
                );
            }
        }
    }
    #[func]
    fn _ratio(&self, v: f64, mut other: Gd<DragField>, lock: Gd<CheckBox>, ratio: f64) {
        if lock.get("button_pressed").to::<bool>() {
            other.call("set_value_no_signal", &[(v * ratio).round().to_variant()]);
        }
    }
    #[func]
    fn _center_confirm(&mut self, w: Gd<DragField>, h: Gd<DragField>, old: Vector2i) {
        let dest = Vector2i::new(w.get_value() as i32, h.get_value() as i32);
        let offset = Vector2i::new(
            (dest.x - old.x).div_euclid(2),
            (dest.y - old.y).div_euclid(2),
        );
        self.resize(1, dest, offset);
    }
    #[func]
    fn _size_confirm(&mut self, w: Gd<DragField>, h: Gd<DragField>) {
        self.resize(
            0,
            Vector2i::new(w.get_value() as i32, h.get_value() as i32),
            Vector2i::ZERO,
        );
    }
    #[func]
    fn _canvas_confirm(
        &mut self,
        l: Gd<DragField>,
        r: Gd<DragField>,
        t: Gd<DragField>,
        b: Gd<DragField>,
        size: Vector2i,
        centered: Gd<CheckBox>,
        w: Gd<DragField>,
        h: Gd<DragField>,
    ) {
        let (dest, offset) = if centered.get("button_pressed").to::<bool>() {
            let dest = Vector2i::new(w.get_value() as i32, h.get_value() as i32);
            (
                dest,
                Vector2i::new(
                    (dest.x - size.x).div_euclid(2),
                    (dest.y - size.y).div_euclid(2),
                ),
            )
        } else {
            margins(&l, &r, &t, &b, size)
        };
        self.resize(1, dest, offset);
    }
    #[func]
    fn _canvas_mode(
        &self,
        on: bool,
        l: Gd<DragField>,
        r: Gd<DragField>,
        t: Gd<DragField>,
        b: Gd<DragField>,
        w: Gd<DragField>,
        h: Gd<DragField>,
        mut preview: Gd<Control>,
    ) {
        for mut field in [l, r, t, b] {
            field.set_visible(!on);
        }
        for mut field in [w, h] {
            field.set_visible(on);
        }
        preview.queue_redraw();
    }
    #[func]
    fn _redraw(&self, _v: f64, mut preview: Gd<Control>) {
        preview.queue_redraw();
    }
    #[func]
    fn _canvas_preview(
        &self,
        l: Gd<DragField>,
        r: Gd<DragField>,
        t: Gd<DragField>,
        b: Gd<DragField>,
        size: Vector2i,
        centered: Gd<CheckBox>,
        w: Gd<DragField>,
        h: Gd<DragField>,
        mut preview: Gd<Control>,
        mut status: Gd<Label>,
        mut dialog: Gd<AcceptDialog>,
        texture: Option<Gd<ImageTexture>>,
    ) {
        let (dest, offset) = if centered.get("button_pressed").to::<bool>() {
            let dest = Vector2i::new(w.get_value() as i32, h.get_value() as i32);
            (
                dest,
                Vector2i::new(
                    (dest.x - size.x).div_euclid(2),
                    (dest.y - size.y).div_euclid(2),
                ),
            )
        } else {
            margins(&l, &r, &t, &b, size)
        };
        status.set_text(&format!(
            "{} × {} px   •   negative values crop",
            dest.x, dest.y
        ));
        let invalid = !(1..=8192).contains(&dest.x) || !(1..=8192).contains(&dest.y);
        dialog
            .call("get_ok_button", &[])
            .to::<Gd<Button>>()
            .set_disabled(invalid);
        if invalid {
            return;
        }
        let k = (320. / size.x.max(dest.x) as f32)
            .min((preview.get_size().y - 20.) / size.y.max(dest.y) as f32);
        let dv = Vector2::new(dest.x as f32, dest.y as f32) * k;
        let pos = (preview.get_size() - dv) * 0.5;
        let rect = Rect2::new(pos, dv);
        if let Some(tex) = texture {
            preview.call(
                "draw_texture_rect",
                &[
                    tex.to_variant(),
                    Rect2::new(
                        pos + Vector2::new(offset.x as f32, offset.y as f32) * k,
                        Vector2::new(size.x as f32, size.y as f32) * k,
                    )
                    .to_variant(),
                    false.to_variant(),
                ],
            );
        }
        preview.call(
            "draw_rect",
            &[
                rect.to_variant(),
                Color::from_rgb(0., 1., 1.).to_variant(),
                false.to_variant(),
                2f32.to_variant(),
            ],
        );
    }
    #[func]
    fn _checkpoint(&mut self, id: i32) {
        self.canvas.clone().unwrap().call("finish_interaction", &[]);
        let mut d = self.doc();
        if id == 0 {
            d.call("make_checkpoint", &[]);
            return;
        }
        let snapshot: Array<Variant> = d.call("checkpoint_image", &[]).to();
        if snapshot.is_empty() {
            let mut label = Label::new_alloc();
            label.set_text("Create a checkpoint in this tab first.");
            self.dialog("Checkpoint", label.upcast());
            return;
        }
        if id == 2 {
            d.call("revert_checkpoint", &[]);
            self.refresh();
            return;
        }
        let size = self.dimensions();
        let current: PackedByteArray = d.call("flatten", &[]).to();
        let saved_size = Vector2i::new(snapshot.at(0).to(), snapshot.at(1).to());
        let mut view = load::<godot::classes::PackedScene>("res://scenes/checkpoint_compare.tscn")
            .instantiate_as::<Control>();
        view.set(
            "before",
            &texture(saved_size, snapshot.at(2).to()).to_variant(),
        );
        view.set("after", &texture(size, current).to_variant());
        self.dialog("Compare checkpoint", view);
    }
}
fn margins(
    l: &Gd<DragField>,
    r: &Gd<DragField>,
    t: &Gd<DragField>,
    b: &Gd<DragField>,
    size: Vector2i,
) -> (Vector2i, Vector2i) {
    let offset = Vector2i::new(l.get_value() as i32, t.get_value() as i32);
    (
        size + offset + Vector2i::new(r.get_value() as i32, b.get_value() as i32),
        offset,
    )
}
fn texture(size: Vector2i, bytes: PackedByteArray) -> Option<Gd<ImageTexture>> {
    use godot::classes::image::Format;
    let image = Image::create_from_data(size.x, size.y, false, Format::RGBA8, &bytes)?;
    ImageTexture::create_from_image(&image)
}
