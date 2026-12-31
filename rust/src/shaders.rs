use crate::{drag_field::DragField, paint_canvas::PaintCanvas, paint_document::PaintDocument};
use godot::classes::{
    AcceptDialog, Button, CheckBox, ColorRect, Control, GridContainer, HBoxContainer,
    IAcceptDialog, InputEvent, InputEventMouseButton, Label, OptionButton, PackedScene,
    ScrollContainer, TabBar, VBoxContainer,
};
use godot::prelude::*;

enum Field {
    Number(&'static str, f64, f64, f64, &'static str),
    Choice(&'static str, &'static [&'static str]),
}
const SPECS: &[(&str, &[Field])] = &[
    (
        "Palette",
        &[Field::Choice(
            "Mapping",
            &["Nearest RGB", "Perceptual", "Ordered dither"],
        )],
    ),
    (
        "Quantization",
        &[
            Field::Number("Colors", 2.0, 256.0, 8.0, ""),
            Field::Choice("Algorithm", &["Median cut", "K-means", "Most frequent"]),
            Field::Choice("Mapping", &["Nearest RGB", "Perceptual", "Ordered dither"]),
        ],
    ),
    (
        "Cube",
        &[
            Field::Number("Rotation X", -360.0, 360.0, -20.0, "°"),
            Field::Number("Rotation Y", -360.0, 360.0, 30.0, "°"),
            Field::Number("Rotation Z", -360.0, 360.0, 0.0, "°"),
            Field::Number("Focal length", 0.05, 1367.0, 34.58, " mm"),
        ],
    ),
    (
        "Sweater",
        &[
            Field::Number("Stitch size", 2.0, 80.0, 8.0, "px"),
            Field::Number("Strength", 0.0, 100.0, 90.0, "%"),
        ],
    ),
    (
        "Squigglevision",
        &[
            Field::Number("Strength", 0.0, 64.0, 3.0, "px"),
            Field::Number("Scale", 1.0, 200.0, 30.0, "px"),
            Field::Number("Rate", 1.0, 30.0, 6.0, "Hz"),
        ],
    ),
    (
        "Highlight",
        &[
            Field::Number("Width", 1.0, 100.0, 12.0, "%"),
            Field::Number("Angle", -180.0, 180.0, 30.0, "°"),
            Field::Number("Cycles/sec", 0.0, 10.0, 0.5, ""),
            Field::Number("Brightness", 0.0, 100.0, 80.0, "%"),
        ],
    ),
    (
        "Sketchy Line 2D",
        &[
            Field::Number("Thickness", 1.0, 32.0, 2.0, "px"),
            Field::Number("Wobble", 0.0, 64.0, 3.0, "px"),
            Field::Number("Rate", 1.0, 30.0, 5.0, "Hz"),
        ],
    ),
    (
        "Canvas Outlines",
        &[
            Field::Number("Thickness", 1.0, 32.0, 4.0, "px"),
            Field::Number("Speed", 0.0, 10.0, 1.0, ""),
            Field::Number("Gaps", 0.0, 100.0, 25.0, "%"),
        ],
    ),
    (
        "Invert",
        &[Field::Number("Strength", 0.0, 100.0, 100.0, "%")],
    ),
    (
        "Grayscale",
        &[Field::Number("Strength", 0.0, 100.0, 100.0, "%")],
    ),
    (
        "Sepia",
        &[Field::Number("Strength", 0.0, 100.0, 100.0, "%")],
    ),
    (
        "Hue shift",
        &[Field::Number("Angle", -180.0, 180.0, 45.0, "°")],
    ),
    (
        "Contrast",
        &[Field::Number("Contrast", -100.0, 100.0, 25.0, "%")],
    ),
    (
        "Brightness",
        &[Field::Number("Brightness", -100.0, 100.0, 15.0, "%")],
    ),
    (
        "Saturation",
        &[Field::Number("Saturation", -100.0, 100.0, 40.0, "%")],
    ),
    ("Posterize", &[Field::Number("Levels", 2.0, 64.0, 5.0, "")]),
    ("Grain", &[Field::Number("Amount", 0.0, 100.0, 15.0, "%")]),
    (
        "Vignette",
        &[Field::Number("Strength", 0.0, 100.0, 65.0, "%")],
    ),
    (
        "Blur",
        &[
            Field::Number("Radius", 1.0, 128.0, 4.0, "px"),
            Field::Number("Mix", 0.0, 100.0, 100.0, "%"),
            Field::Choice("Mode", &["Box", "Soft", "Horizontal", "Vertical"]),
        ],
    ),
    (
        "Glow",
        &[
            Field::Number("Radius", 1.0, 128.0, 10.0, "px"),
            Field::Number("Intensity", 0.0, 1000.0, 350.0, "%"),
            Field::Choice("Mode", &["Box", "Soft", "Horizontal", "Vertical"]),
        ],
    ),
    (
        "3D",
        &[
            Field::Number("Rotation X", -360.0, 360.0, 0.0, "°"),
            Field::Number("Rotation Y", -360.0, 360.0, 30.0, "°"),
            Field::Number("Rotation Z", -360.0, 360.0, 0.0, "°"),
            Field::Number("Focal length", 0.05, 1367.0, 51.87, " mm"),
        ],
    ),
    (
        "Cel / Toon • Depth",
        &[
            Field::Number("Light angle", -360.0, 360.0, -60.0, "°"),
            Field::Number("Depth", 1.0, 200.0, 50.0, ""),
            Field::Number("Threshold", 0.0, 100.0, 50.0, "%"),
            Field::Number("Rim", 0.0, 100.0, 40.0, "%"),
        ],
    ),
    (
        "Transform",
        &[
            Field::Number("Position X", -10000.0, 10000.0, 0.0, "px"),
            Field::Number("Position Y", -10000.0, 10000.0, 0.0, "px"),
            Field::Number("Scale", 1.0, 1000.0, 100.0, "%"),
            Field::Number("Rotation", -360.0, 360.0, 0.0, "°"),
        ],
    ),
    (
        "Gradient",
        &[
            Field::Number("From X", -1000., 1000., 0., "%"),
            Field::Number("From Y", -1000., 1000., 50., "%"),
            Field::Number("To X", -1000., 1000., 100., "%"),
            Field::Number("To Y", -1000., 1000., 50., "%"),
            Field::Choice("Shape", &["Linear", "Radial", "Square", "Conic"]),
            Field::Choice("Repeat", &["None", "Repeat", "Mirror"]),
            Field::Number("Offset", -1000., 1000., 0., "%"),
            Field::Number("Strength", 0., 100., 100., "%"),
        ],
    ),
    (
        "Tile",
        &[
            Field::Choice(
                "Pattern",
                &[
                    "Grid",
                    "Brick",
                    "Half-drop",
                    "Mirror X",
                    "Mirror Y",
                    "Mirror both",
                    "Alternate 180°",
                    "Checkerboard",
                    "Quarter turns",
                ],
            ),
            Field::Number("Scale", 1., 1000., 50., "%"),
            Field::Number("Gap X", 0., 4096., 0., "px"),
            Field::Number("Gap Y", 0., 4096., 0., "px"),
            Field::Number("Offset X", -10000., 10000., 0., "px"),
            Field::Number("Offset Y", -10000., 10000., 0., "px"),
            Field::Number("Rotation", -360., 360., 0., "°"),
            Field::Number("Stagger", -100., 100., 50., "%"),
        ],
    ),
    (
        "Custom shader",
        &[
            Field::Number("Mix", 0., 100., 100., "%"),
            Field::Number("P", 0., 100., 50., "%"),
            Field::Number("Q", 0., 100., 50., "%"),
            Field::Number("S", 0., 100., 50., "%"),
        ],
    ),
    (
        "3D Revolve",
        &[
            Field::Choice("Profile", &["Widest side", "Right", "Left"]),
            Field::Number("Axis X", 0., 100., 50., "%"),
            Field::Number("Radius", 1., 400., 100., "%"),
            Field::Number("Height", 1., 400., 100., "%"),
            Field::Number("Tilt", -90., 90., 18., "°"),
            Field::Number("Light angle", -360., 360., -45., "°"),
            Field::Number("Shading", 0., 100., 60., "%"),
            Field::Number("Gloss", 0., 100., 20., "%"),
        ],
    ),
];
const REVOLVE: usize = 28;
const CUSTOM: usize = 27;
// The first four values live on the filter pass. The remaining four
// follow the original 32 shader parameters in the project format.
const GRADIENT: usize = 25;
const TILE: usize = 26;
// Bits 26 and 27 already hold the active shader page in saved projects.
fn open_bit(i: usize) -> i32 {
    1 << if i >= 26 { i + 2 } else { i }
}
const GRADIENT_KEY: usize = (GRADIENT + 1) * 8;
pub(crate) fn discrete(id: usize) -> bool {
    matches!(id, 10 | 18 | 21)
        || (id >= 24
            && SPECS
                .get(id / 8 - 3)
                .and_then(|s| s.1.get(id % 8))
                .is_some_and(|f| matches!(f, Field::Choice(..))))
}
// Stable property IDs reserve eight slots per shader, including extra controls.
pub(crate) fn property_spec(id: usize) -> Option<(String, f32, f32)> {
    let section = (id / 8).checked_sub(1)?;
    let field = id % 8;
    let (name, low, high) = match (section, field) {
        (0, 0) => ("Pixel size", 1., 128.),
        (0, 1) => ("Threshold", 1., 100.),
        (0, 2) => ("Sharp", 0., 1.),
        (1, 2) => ("Position", 0., 2.),
        (1, 3) => ("Color", 0., 16777215.),
        (1, 5) => ("Directions", 0., 511.),
        (1, 0) => ("Thickness", 1., 64.),
        (1, 1) => ("Opacity", 0., 100.),
        (1, 4) => ("Edge blur", 0., 64.),
        (22, 4) => ("Depth %", 1., 100.),
        (s, j) if s >= 2 => match SPECS.get(s - 2)?.1.get(j)? {
            Field::Number(n, l, h, _, _) => (*n, *l as f32, *h as f32),
            Field::Choice(n, choices) => (*n, 0., (choices.len() - 1) as f32),
        },
        _ => return None,
    };
    let group = match section {
        0 => "Pixelize",
        1 => "Outline",
        s => SPECS[s - 2].0,
    };
    Some((format!("{group} · {name}"), low, high))
}
#[derive(Clone)]
enum Value {
    Number(Gd<DragField>, f64),
    Choice(Gd<OptionButton>),
}
impl Value {
    fn read(&self) -> f32 {
        match self {
            Self::Number(n, _) => n.get("value").to::<f64>() as f32,
            Self::Choice(n) => n.get("selected").to::<i32>() as f32,
        }
    }
    fn write(&mut self, v: f32) {
        match self {
            Self::Number(n, _) => {
                n.call("set_value_no_signal", &[(v as f64).to_variant()]);
            }
            Self::Choice(n) => {
                n.select(v as i32);
            }
        }
    }
    fn reset(&mut self) {
        let v = match self {
            Self::Number(_, d) => *d as f32,
            Self::Choice(_) => 0.,
        };
        self.write(v);
    }
}
struct Section {
    header: Gd<HBoxContainer>,
    body: Gd<VBoxContainer>,
    toggle: Gd<CheckBox>,
    arrow: Gd<Button>,
    apply: Gd<Button>,
    rank: i32,
    fields: Vec<Value>,
    open: bool,
    color: bool,
}
#[derive(GodotClass)]
#[class(base=AcceptDialog)]
pub struct PaintShaders {
    base: Base<AcceptDialog>,
    canvas: Option<Gd<PaintCanvas>>,
    doc: Option<Gd<PaintDocument>>,
    packs: Vec<std::sync::Arc<crate::formula::Shader>>,
    available: Vec<std::sync::Arc<crate::formula::Shader>>,
    picker: Option<Gd<OptionButton>>,
    sections: Vec<Section>,
    extras: Vec<Value>,
    diamonds: Vec<(usize, Gd<Button>)>,
    directions: Vec<Gd<Button>>,
    palette: Vec<Gd<Button>>,
    swatches: Option<Gd<GridContainer>>,
    tint: Option<Gd<ColorRect>>,
    sharp: Option<Gd<CheckBox>>,
    placement: Option<Gd<OptionButton>>,
    pages: Option<Gd<TabBar>>,
    hint: Option<Gd<Label>>,
    scroll: Option<Gd<ScrollContainer>>,
    group: bool,
    editing: bool,
    order_grid: Option<Gd<GridContainer>>,
    order_help: Option<Gd<Label>>,
    apply_all: Option<Gd<Button>>,
    slots: Vec<Gd<Button>>,
    dragging: Option<usize>,
    lenses: [Option<(f32, f32, f32)>; 2],
}
fn row(parent: &mut Gd<VBoxContainer>, caption: &str, control: &Gd<Control>) -> Gd<HBoxContainer> {
    let mut r = HBoxContainer::new_alloc();
    let mut l = Label::new_alloc();
    l.set_text(caption);
    l.set_custom_minimum_size(Vector2::new(120., 0.));
    let mut c = control.clone();
    c.set("size_flags_horizontal", &3i32.to_variant());
    r.add_child(&l);
    r.add_child(&c);
    parent.add_child(&r);
    r
}
fn pressed(n: &Gd<CheckBox>) -> bool {
    n.get("button_pressed").to()
}
fn check(n: &mut Gd<CheckBox>, v: bool) {
    n.call("set_pressed_no_signal", &[v.to_variant()]);
}
#[godot_api]
impl IAcceptDialog for PaintShaders {
    fn init(base: Base<AcceptDialog>) -> Self {
        Self {
            base,
            canvas: None,
            doc: None,
            packs: vec![],
            available: vec![],
            picker: None,
            sections: vec![],
            extras: vec![],
            diamonds: vec![],
            directions: vec![],
            palette: vec![],
            swatches: None,
            tint: None,
            sharp: None,
            placement: None,
            pages: None,
            hint: None,
            scroll: None,
            group: false,
            editing: false,
            order_grid: None,
            order_help: None,
            apply_all: None,
            slots: vec![],
            dragging: None,
            lenses: [None; 2],
        }
    }
    fn ready(&mut self) {
        let owner = self.to_gd();
        let mut scroll = ScrollContainer::new_alloc();
        scroll.set("follow_focus", &true.to_variant());
        scroll.set("horizontal_scroll_mode", &0i32.to_variant());
        self.base_mut().add_child(&scroll);
        let mut body = VBoxContainer::new_alloc();
        body.set("size_flags_horizontal", &3i32.to_variant());
        body.set_name("ShaderBody");
        scroll.add_child(&body);
        self.scroll = Some(scroll);
        let mut hint = Label::new_alloc();
        hint.set("autowrap_mode", &3i32.to_variant());
        body.add_child(&hint);
        self.hint = Some(hint);
        let mut pages = TabBar::new_alloc();
        pages.add_tab();
        pages.set_tab_title(0, "Effects");
        pages.add_tab();
        pages.set_tab_title(1, "Color");
        pages.add_tab();
        pages.set_tab_title(2, "Order");
        pages.connect("tab_changed", &owner.callable("_page"));
        body.add_child(&pages);
        self.pages = Some(pages);
        let mut all = Button::new_alloc();
        all.set_name("ApplyAll");
        all.set_text("Apply all enabled shaders");
        all.set_tooltip_text("Bake the full stack, including the layer mask, into pixels. Groups merge visible members. Undo restores the editable layer.");
        all.connect("pressed", &owner.callable("_apply_all"));
        body.add_child(&all);
        self.apply_all = Some(all);
        let help = Label::new_alloc();
        body.add_child(&help);
        self.order_help = Some(help);
        let mut grid = GridContainer::new_alloc();
        grid.set_name("ShaderOrder");
        grid.set_columns(2);
        for slot in 0..SPECS.len() + 2 {
            let mut card = Button::new_alloc();
            card.set_custom_minimum_size(Vector2::new(210., 42.));
            card.set("size_flags_horizontal", &3i32.to_variant());
            card.set("alignment", &0i32.to_variant());
            card.set("mouse_default_cursor_shape", &6i32.to_variant());
            card.set("focus_mode", &0i32.to_variant());
            card.connect(
                "gui_input",
                &owner
                    .callable("_order_input")
                    .bind(&[(slot as i32).to_variant()]),
            );
            grid.add_child(&card);
            self.slots.push(card);
        }
        body.add_child(&grid);
        self.order_grid = Some(grid);
        self.section(&mut body, "Pixelize", false);
        self.number(0, "Pixel size", 1., 128., 8., "px", false);
        let mut sharp = CheckBox::new_alloc();
        sharp.set_text("Sharp");
        sharp.connect(
            "toggled",
            &owner.callable("_changed").bind(&[10i32.to_variant()]),
        );
        let mut line = HBoxContainer::new_alloc();
        self.sections[0].body.add_child(&line);
        line.add_child(&sharp);
        self.add_diamond(10, line.upcast());
        self.sharp = Some(sharp);
        self.number(0, "Threshold", 1., 100., 1., "%", false);
        self.section(&mut body, "Outline", false);
        self.number(1, "Thickness", 1., 64., 3., "px", false);
        let mut placement = OptionButton::new_alloc();
        for x in ["Outer", "Inner", "Center"] {
            placement.add_item(x);
        }
        placement.connect(
            "item_selected",
            &owner.callable("_changed").bind(&[18i32.to_variant()]),
        );
        row(
            &mut self.sections[1].body,
            "Position",
            &placement.clone().upcast(),
        );
        self.add_diamond(18, placement.get_parent().unwrap());
        self.placement = Some(placement);
        let mut chip =
            load::<PackedScene>("res://scenes/color_swatch.tscn").instantiate_as::<Button>();
        chip.set("edit_alpha", &false.to_variant());
        chip.connect("color_changed", &owner.callable("_outline_color"));
        row(&mut self.sections[1].body, "Color", &chip.clone().upcast());
        self.add_diamond(19, chip.get_parent().unwrap());
        self.tint = Some(chip.get_node_as::<ColorRect>("Chip"));
        self.number(1, "Opacity", 0., 100., 100., "%", false);
        let mut grid = GridContainer::new_alloc();
        grid.set_columns(3);
        for i in 0..9 {
            let mut b = Button::new_alloc();
            b.set_custom_minimum_size(Vector2::new(26., 26.));
            b.set("toggle_mode", &true.to_variant());
            b.set_disabled(i == 4);
            if i == 4 {
                b.set_text("●");
            }
            b.connect(
                "toggled",
                &owner.callable("_changed").bind(&[21i32.to_variant()]),
            );
            grid.add_child(&b);
            self.directions.push(b);
        }
        let directions = row(&mut self.sections[1].body, "Directions", &grid.upcast());
        self.add_diamond(21, directions.upcast());
        self.number(1, "Edge blur", 0., 64., 0., "px", true);
        for (id, (name, fields)) in SPECS.iter().enumerate() {
            let i = id + 2;
            self.section(&mut body, name, (8..=17).contains(&id) || i == GRADIENT);
            if i == CUSTOM {
                let mut picker = OptionButton::new_alloc();
                picker.set_name("PackShader");
                picker.set("fit_to_longest_item", &false.to_variant());
                picker.connect("item_selected", &owner.callable("_choose_pack"));
                self.sections[i].body.add_child(&picker);
                self.picker = Some(picker);
            }
            if i == REVOLVE {
                self.sections[i].body.set_name("RevolveSettings");
                self.sections[i].toggle.set_tooltip_text("Spin the outer painted edge of each row through 360°. Axis X is measured across the image. Use a transparent background. Positive tilt shows the top.");
            }
            if i == TILE {
                self.sections[i].body.set_name("TileSettings");
                self.sections[i].toggle.set_tooltip_text("Repeat visible contents across the canvas. Stagger shifts alternating rows in Brick and columns in Half-drop.");
            }
            if i == GRADIENT {
                self.sections[i].body.set_name("GradientSettings");
            }
            for f in *fields {
                match f {
                    Field::Number(n, l, h, d, s) => self.number(i, n, *l, *h, *d, s, false),
                    Field::Choice(n, choices) => {
                        let mut m = OptionButton::new_alloc();
                        for c in *choices {
                            m.add_item(*c);
                        }
                        let id = (i + 1) * 8 + self.sections[i].fields.len();
                        m.connect(
                            "item_selected",
                            &owner.callable("_changed").bind(&[(id as i32).to_variant()]),
                        );
                        row(&mut self.sections[i].body, n, &m.clone().upcast());
                        self.add_diamond(id, m.get_parent().unwrap());
                        self.sections[i].fields.push(Value::Choice(m));
                    }
                }
            }
            if id == 20 {
                self.number(i, "Depth %", 1., 100., 15., "%", true);
            }
            if id == 0 {
                let mut actions = HBoxContainer::new_alloc();
                for (caption, method) in [("+ Color", "_add_color"), ("Sample layer", "_sample")] {
                    let mut b = Button::new_alloc();
                    b.set_text(caption);
                    b.connect("pressed", &owner.callable(method));
                    actions.add_child(&b);
                }
                self.sections[i].body.add_child(&actions);
                let mut g = GridContainer::new_alloc();
                g.set_columns(8);
                self.sections[i].body.add_child(&g);
                self.swatches = Some(g);
            }
        }
        self.base_mut().call(
            "connect",
            &[
                "visibility_changed".to_variant(),
                owner.callable("_finish").to_variant(),
                1i32.to_variant(),
            ],
        );
        self.base_mut()
            .connect("close_requested", &owner.callable("hide"));
        self._page(0);
    }
}
impl PaintShaders {
    fn section(&mut self, parent: &mut Gd<VBoxContainer>, name: &str, color: bool) {
        let i = self.sections.len() as i32;
        let owner = self.to_gd();
        let mut header = HBoxContainer::new_alloc();
        let mut arrow = Button::new_alloc();
        arrow.set_text("▸");
        arrow.connect("pressed", &owner.callable("_fold").bind(&[i.to_variant()]));
        header.add_child(&arrow);
        let mut toggle = CheckBox::new_alloc();
        toggle.set_text(name);
        toggle.set("size_flags_horizontal", &3i32.to_variant());
        toggle.connect(
            "toggled",
            &owner.callable("_toggle").bind(&[i.to_variant()]),
        );
        header.add_child(&toggle);
        let mut apply = Button::new_alloc();
        apply.set_text("Apply");
        apply.connect("pressed", &owner.callable("_apply").bind(&[i.to_variant()]));
        header.add_child(&apply);
        parent.add_child(&header);
        let body = VBoxContainer::new_alloc();
        parent.add_child(&body);

        self.sections.push(Section {
            header,
            body,
            toggle,
            arrow,
            apply,
            rank: -1,
            fields: vec![],
            open: false,
            color,
        });
    }
    fn make_number(
        &self,
        parent: &mut Gd<VBoxContainer>,
        name: &str,
        low: f64,
        high: f64,
        default: f64,
        suffix: &str,
    ) -> Value {
        let mut f = DragField::new_alloc();
        let lens = name == "Focal length";
        let fractional = self.sections.len() == REVOLVE + 1
            || (self.sections.len() == GRADIENT + 1)
            || (self.sections.len() == TILE + 1
                && matches!(name, "Scale" | "Stagger" | "Rotation"))
            || matches!(name, "Speed" | "Cycles/sec" | "Opacity");
        for (k, v) in [
            ("min_value", low.to_variant()),
            ("max_value", high.to_variant()),
            (
                "step",
                (if lens {
                    0.01f64
                } else if fractional {
                    0.1f64
                } else {
                    1.
                })
                .to_variant(),
            ),
            (
                "precision",
                (if lens {
                    2i32
                } else if fractional {
                    1i32
                } else {
                    0
                })
                .to_variant(),
            ),
            (
                "sensitivity",
                (if fractional { 0.1f64 } else { 1. }).to_variant(),
            ),
            ("suffix", suffix.to_variant()),
            ("show_progress", (suffix == "%").to_variant()),
        ] {
            f.set(k, &v);
        }
        f.call("set_value_no_signal", &[default.to_variant()]);
        let mut r = row(parent, name, &f.clone().upcast());
        let owner = self.to_gd();

        let mut reset = Button::new_alloc();
        reset.set_text("↺");
        reset.connect(
            "pressed",
            &owner
                .callable("_reset")
                .bind(&[f.to_variant(), default.to_variant()]),
        );
        r.add_child(&reset);
        Value::Number(f, default)
    }
    fn add_diamond(&mut self, id: usize, mut parent: Gd<Node>) {
        let mut b = Button::new_alloc();
        b.set_text("◇");
        b.set("focus_mode", &0i32.to_variant());
        b.set_name(&format!("Key{id}"));
        b.connect(
            "pressed",
            &self
                .to_gd()
                .callable("_diamond")
                .bind(&[(id as i32).to_variant()]),
        );
        parent.add_child(&b);
        self.diamonds.push((id, b));
    }
    fn number(&mut self, i: usize, name: &str, l: f64, h: f64, d: f64, s: &str, extra: bool) {
        let mut body = self.sections[i].body.clone();
        let f = self.make_number(&mut body, name, l, h, d, s);
        let id = (i + 1) * 8
            + if extra {
                4
            } else {
                self.sections[i].fields.len()
            };
        if let Value::Number(field, _) = &f {
            let mut field = field.clone();
            field.connect(
                "value_changed",
                &self
                    .to_gd()
                    .callable("_animated_value")
                    .bind(&[(id as i32).to_variant()]),
            );
            self.add_diamond(id, field.get_parent().unwrap());
        }
        if extra {
            self.extras.push(f);
        } else {
            self.sections[i].fields.push(f);
        }
    }
    fn colors(&self) -> PackedColorArray {
        let mut out = PackedColorArray::new();
        for b in &self.palette {
            out.push(b.get_node_as::<ColorRect>("Chip").get_color());
        }
        out
    }
    fn set_palette(&mut self, colors: PackedColorArray) {
        for mut b in self.palette.drain(..) {
            self.swatches.as_mut().unwrap().remove_child(&b);
            b.queue_free();
        }
        for &c in colors.as_slice().iter().take(64) {
            self.swatch(c);
        }
    }
    fn swatch(&mut self, c: Color) {
        if self.palette.len() >= 64 {
            return;
        }
        let mut b =
            load::<PackedScene>("res://scenes/color_swatch.tscn").instantiate_as::<Button>();
        b.set("edit_alpha", &false.to_variant());
        b.set_custom_minimum_size(Vector2::new(44., 30.));
        self.swatches.as_mut().unwrap().add_child(&b);
        b.get_node_as::<ColorRect>("Chip").set_color(c);
        let owner = self.to_gd();
        b.connect("color_changed", &owner.callable("_color_changed"));
        let remove_callback = owner.callable("_remove_color").bind(&[b.to_variant()]);
        b.connect("gui_input", &remove_callback);
        self.palette.push(b);
    }
    fn enabled_order(&self) -> Vec<usize> {
        let mut ids: Vec<_> = (0..self.sections.len())
            .filter(|&i| pressed(&self.sections[i].toggle))
            .collect();
        ids.sort_by_key(|&i| {
            let rank = self.sections[i].rank;
            if rank < 0 { i32::MAX } else { rank }
        });
        ids
    }
    fn refresh_panels(&mut self) {
        let selected = self.picker.as_ref().map(|p| p.get_selected() as usize);
        let program = selected.and_then(|i| self.available.get(i));
        if let Some(program) = program {
            for (field, label) in self.sections[CUSTOM].fields[1..]
                .iter()
                .zip(&program.labels)
            {
                if let Value::Number(input, _) = field {
                    let mut row = input.get_parent().unwrap().cast::<Control>();
                    row.set_visible(label.is_some());
                    if let Some(name) = label {
                        row.get_child(0).unwrap().cast::<Label>().set_text(name);
                    }
                }
            }
        }
        let page = self.pages.as_ref().unwrap().get("current_tab").to::<i32>();
        let color = page == 1;
        let order = self.enabled_order();
        let live_shape = self.doc.as_ref().is_some_and(|d| d.bind().selected_shape());
        self.apply_all
            .as_mut()
            .unwrap()
            .set_disabled(order.is_empty() || live_shape);
        self.order_grid.as_mut().unwrap().set_visible(page == 2);
        let help = self.order_help.as_mut().unwrap();
        help.set_visible(page == 2);
        if page == 2 {
            help.set_text(if order.is_empty() {
                "Enable shaders in Effects or Color to arrange them here."
            } else {
                "Drag to reorder. Shaders run from 1 onward."
            });
            for (i, card) in self.slots.iter_mut().enumerate() {
                card.set_visible(i < order.len());
                if let Some(&id) = order.get(i) {
                    let name = if id == CUSTOM {
                        program.map_or_else(GString::new, |p| GString::from(&p.name))
                    } else {
                        self.sections[id].toggle.get_text()
                    };
                    card.set_text(&format!("  {}    {name}", i + 1));
                    card.set_modulate(if self.dragging == Some(i) {
                        Color::from_rgb(0.45, 0.87, 1.)
                    } else {
                        Color::WHITE
                    });
                }
            }
        }
        let tile = &self.sections[TILE];
        if let Value::Number(stagger, _) = &tile.fields[7] {
            stagger
                .get_parent()
                .unwrap()
                .cast::<Control>()
                .set_visible(matches!(tile.fields[0].read() as i32, 1 | 2));
        }
        for (i, s) in self.sections.iter_mut().enumerate() {
            let visible =
                page != 2 && s.color == color && (i != CUSTOM || !self.available.is_empty());
            s.header.set_visible(visible);
            s.body.set_visible(visible && s.open);
            s.arrow.set_text(if s.open { "▾" } else { "▸" });
            s.apply.set_disabled(live_shape || !pressed(&s.toggle));
        }
    }
}
#[godot_api]
impl PaintShaders {
    #[func]
    fn set_pack_shaders(&mut self, sources: PackedStringArray) {
        self.packs = sources
            .as_slice()
            .iter()
            .filter_map(|s| {
                crate::formula::Shader::compile(&s.to_string()).map(std::sync::Arc::new)
            })
            .collect();
    }
    #[func]
    fn _choose_pack(&mut self, index: i32) {
        if !self.editing || index < 0 || index as usize >= self.available.len() {
            return;
        }
        self.picker.as_mut().unwrap().select(index);
        check(&mut self.sections[CUSTOM].toggle, true);
        self._preview();
    }
    #[func]
    fn gradient_values(&self) -> PackedFloat32Array {
        let v: Vec<_> = self.sections[GRADIENT]
            .fields
            .iter()
            .map(Value::read)
            .collect();
        v.as_slice().into()
    }
    #[func]
    fn gradient_changed(&mut self, data: PackedByteArray) {
        if !self.editing || !crate::paint_document::gradient::valid(data.as_slice()) {
            return;
        }
        self.doc
            .as_mut()
            .unwrap()
            .bind_mut()
            .preview_gradient(data.clone());
        let bytes = data.as_slice();
        for j in 0..6 {
            let v = if j < 4 {
                crate::paint_document::gradient::coord(bytes, 2 + 4 * j) * 100.
            } else {
                bytes[j - 4] as f32
            };
            let field = &mut self.sections[GRADIENT].fields[j];
            let old = field.read();
            field.write(v);
            if old != field.read() {
                self.doc.as_mut().unwrap().bind_mut().shader_key(
                    GRADIENT_KEY + j,
                    field.read(),
                    false,
                );
            }
        }
        check(&mut self.sections[GRADIENT].toggle, true);
        self.sections[GRADIENT].open = true;
        self.refresh_keys();
        self._preview();
    }
    #[func]
    fn edit_shaders(&mut self, group: bool, target: GString) {
        self.editing = false;
        self.group = group;
        let canvas = self
            .base()
            .get_parent()
            .unwrap()
            .get_node_as::<PaintCanvas>("%PaintCanvas");
        let doc = canvas.bind().document.clone();
        self.canvas = Some(canvas);
        self.doc = Some(doc.clone());
        let mut doc = doc;
        let fx = doc
            .call("shader_settings", &[group.to_variant()])
            .to::<Array<Variant>>();
        let filters = doc.call("filter_settings", &[]).to::<Array<Variant>>();
        let data = filters.at(1).to::<PackedFloat32Array>();
        let params = doc.call("shader_params", &[]).to::<PackedFloat32Array>();
        let flags = doc.call("open_sections", &[]).to::<i32>();
        self.lenses = [None; 2];
        self.available = self.packs.clone();
        let mut selected = 0;
        if let Some(saved) = doc.bind().pack_shader() {
            selected = if let Some(i) = self.available.iter().position(|p| p.source == saved.source)
            {
                i
            } else {
                self.available.push(saved);
                self.available.len() - 1
            };
        }
        let picker = self.picker.as_mut().unwrap();
        picker.clear();
        for s in &self.available {
            picker.add_item(&s.name);
        }
        if !self.available.is_empty() {
            picker.select(selected as i32);
        }
        self.base_mut().set_title(&format!("Shaders — {target}"));
        for (i, s) in self.sections.iter_mut().enumerate() {
            s.open = flags & open_bit(i) != 0;
            s.rank = params
                .as_slice()
                .get(if i >= CUSTOM { 44 + i - CUSTOM } else { 5 + i })
                .copied()
                .unwrap_or(-1.) as i32;
            if i == TILE && params.len() < 44 {
                // Earlier versions filled the unused rank slot with zero.
                s.rank = -1;
            }
            s.apply
                .set_text(if group { "Apply & merge" } else { "Apply" });
            for f in &mut s.fields {
                f.reset();
            }
            check(&mut s.toggle, false);
            // Keep the editor settings when the gradient pass is switched off.
            if i == GRADIENT && params.len() >= 40 && doc.bind().has_gradient_data() {
                for (j, f) in s.fields.iter_mut().enumerate() {
                    f.write(params.as_slice()[if j < 4 { 36 + j } else { 32 + j - 4 }]);
                }
            }
            if i >= 2 {
                if let Some(p) = data
                    .as_slice()
                    .chunks_exact(6)
                    .find(|p| p[0] as usize == i - 2)
                {
                    check(&mut s.toggle, true);
                    for (j, f) in s.fields.iter_mut().enumerate() {
                        if j >= 4 && matches!(i, GRADIENT | TILE | REVOLVE) {
                            let base = match i {
                                TILE => 40,
                                REVOLVE => 46,
                                _ => 32,
                            };
                            if let Some(&v) = params.as_slice().get(base + j - 4) {
                                f.write(v);
                            }
                        } else if j == 3 && matches!(i, 4 | 22) {
                            // Match the old projection on a 36 mm gate. Retain the exact
                            // saved pair until the user actually adjusts the lens.
                            let k = usize::from(i == 22);
                            let zoom = params
                                .as_slice()
                                .get(2 + k)
                                .copied()
                                .unwrap_or([100., 150.][k]);
                            let fov = p[j + 2];
                            f.write(
                                18. * (zoom / 100.).clamp(0.01, 10.)
                                    / (fov.clamp(15., 130.).to_radians() * 0.5).tan(),
                            );
                            self.lenses[k] = Some((f.read(), fov, zoom));
                        } else {
                            f.write(p[j + 2]);
                        }
                    }
                }
            }
        }
        let block = fx.at(0).to::<i32>();
        let radius = fx.at(1).to::<i32>();
        check(&mut self.sections[0].toggle, block > 0);
        check(&mut self.sections[1].toggle, radius > 0);
        self.sections[0].fields[0].write(if block > 0 { block as f32 } else { 8. });
        self.sections[0].fields[1].write(fx.at(5).to::<i32>().max(1) as f32);
        self.sections[1].fields[0].write(if radius > 0 { radius as f32 } else { 3. });
        check(
            self.sharp.as_mut().unwrap(),
            block == 0 || fx.at(4).to::<bool>(),
        );
        self.placement
            .as_mut()
            .unwrap()
            .select(fx.at(2).to::<i32>());
        let mut c = if radius > 0 {
            fx.at(3).to::<Color>()
        } else {
            Color::BLACK
        };
        self.sections[1].fields[1].write(c.a * 100.);
        c.a = 1.;
        self.tint.as_mut().unwrap().set_color(c);
        self.set_palette(filters.at(2).to());
        for (i, e) in self.extras.iter_mut().enumerate() {
            if params.len() >= 32 {
                e.write(params.as_slice()[[1, 4][i]]);
            } else {
                e.reset();
            }
        }
        for (i, b) in self.directions.iter_mut().enumerate() {
            b.call(
                "set_pressed_no_signal",
                &[
                    (params.len() < 32 || (params.as_slice()[0] as i32) & (1 << i) != 0)
                        .to_variant(),
                ],
            );
        }
        let pages = self.pages.as_mut().unwrap();
        pages.set_block_signals(true);
        pages.set("current_tab", &((flags >> 26) & 3).min(2).to_variant());
        pages.set_block_signals(false);
        self.dragging = None;
        self.scroll.as_mut().unwrap().set_v_scroll(0);
        self.hint.as_mut().unwrap().set_text(if doc.bind().selected_shape() {"Shaders stay editable on shapes. Rasterize the shape before baking effects."} else if group {
            "Apply merges visible members into one layer. Hidden members stay separate."
        } else {
            "Apply bakes one shader into drawings. Apply all includes the mask and every enabled shader."
        });
        self.refresh_panels();
        self.editing = true;
        self.refresh_keys();
        let height = self.canvas.as_ref().unwrap().get_viewport_rect().size.y;
        self.scroll
            .as_mut()
            .unwrap()
            .set_custom_minimum_size(Vector2::new(480., (height - 136.).clamp(80., 560.)));
        self.base_mut().reset_size();
        self.base_mut().call("popup_centered", &[]);
        // Leave the middle of the artwork visible while reordering.
        if self.base().is_embedded() {
            let width = self.canvas.as_ref().unwrap().get_viewport_rect().size.x as i32;
            let mut position = self.base().get_position();
            position.x = (width - self.base().get_size().x - 12).max(0);
            self.base_mut().set_position(position);
        }
    }
    #[func]
    fn _order_input(&mut self, event: Gd<InputEvent>, slot: i32) {
        if !self.editing {
            return;
        }
        if let Ok(b) = event.clone().try_cast::<InputEventMouseButton>() {
            if b.get("button_index").to::<i32>() == 1 {
                self.dragging = b.is_pressed().then_some(slot as usize);
                self.refresh_panels();
            }
            return;
        }
        let Some(from) = self.dragging else { return };
        let Ok(m) = event.try_cast::<godot::classes::InputEventMouseMotion>() else {
            return;
        };
        if m.get("button_mask").to::<i32>() & 1 == 0 {
            self.dragging = None;
            self.refresh_panels();
            return;
        }
        let point = self.slots[slot as usize].get_global_position() + m.get_position();
        let mut order = self.enabled_order();
        let Some(to) = self
            .slots
            .iter()
            .take(order.len())
            .position(|b| b.get_global_rect().contains_point(point))
        else {
            return;
        };
        if from == to || from >= order.len() {
            return;
        }
        let id = order.remove(from);
        order.insert(to, id);
        for s in &mut self.sections {
            s.rank = -1;
        }
        for (rank, id) in order.into_iter().enumerate() {
            self.sections[id].rank = rank as i32;
        }
        self.dragging = Some(to);
        self._preview();
    }
    #[func]
    fn _apply_all(&mut self) {
        if !self.editing || self.enabled_order().is_empty() {
            return;
        }
        self._preview();
        // Undoing a bake should bring back the exact stack the user saw.
        self.doc.as_mut().unwrap().bind_mut().commit_action();
        if self
            .doc
            .clone()
            .unwrap()
            .call("apply_all_shaders", &[self.group.to_variant()])
            .to::<bool>()
        {
            self.base_mut().call_deferred("hide", &[]);
        } else {
            self.hint
                .as_mut()
                .unwrap()
                .set_text("Show at least one group member before applying.");
        }
    }
    #[func]
    fn _page(&mut self, _i: i32) {
        self.dragging = None;
        self.scroll.as_mut().unwrap().set_v_scroll(0);
        self.refresh_panels();
    }
    #[func]
    fn _fold(&mut self, i: i32) {
        let s = &mut self.sections[i as usize];
        s.open = !s.open;
        self.refresh_panels();
    }
    #[func]
    fn _toggle(&mut self, on: bool, i: i32) {
        if !self.editing {
            return;
        }
        if on && i as usize == GRADIENT && !self.doc.as_ref().unwrap().bind().has_gradient_data() {
            let data = self.canvas.as_ref().unwrap().bind().gradient_data.clone();
            self.gradient_changed(data);
            return;
        }
        if on && i as usize == GRADIENT {
            for j in 0..8 {
                if let Some(v) = self
                    .doc
                    .as_ref()
                    .unwrap()
                    .bind()
                    .shader_sample(GRADIENT_KEY + j)
                {
                    self.sections[GRADIENT].fields[j].write(v);
                }
            }
        }
        self.sections[i as usize].open = on;
        self._preview();
    }
    #[func]
    fn _color_changed(&mut self) {
        self.base_mut().call_deferred("_preview", &[]);
    }
    fn refresh_keys(&mut self) {
        let Some(doc) = &self.doc else { return };
        let doc = doc.bind();
        for (id, b) in &mut self.diamonds {
            let state = doc.shader_key_state(*id);
            b.set_text(if state == 2 { "◆" } else { "◇" });
            b.set_modulate(if state == 0 {
                Color::WHITE
            } else {
                Color::from_rgb(1., 0.74, 0.33)
            });
            b.set_tooltip_text(if state == 2 {
                "Remove key at this frame"
            } else {
                "Key this value at the current frame"
            });
        }
    }
    #[func]
    fn _diamond(&mut self, id: i32) {
        if !self.editing {
            return;
        }
        self._preview();
        let id = id as usize;
        let value = self.parameter(id);
        let mut doc = self.doc.clone().unwrap();
        doc.bind_mut().shader_key(id, value, true);
        if let Some(v) = doc.bind().shader_sample(id) {
            self.set_parameter(id, v);
        }
        self.refresh_keys();
        self.canvas.clone().unwrap().call("reload_document", &[]);
    }
    #[func]
    fn _animated_value(&mut self, v: f64, id: i32) {
        if self.editing {
            self.doc
                .as_mut()
                .unwrap()
                .bind_mut()
                .shader_key(id as usize, v as f32, false);
            self.refresh_keys();
            self.base_mut().call_deferred("_preview", &[]);
        }
    }
    fn parameter(&self, id: usize) -> f32 {
        match id {
            10 => u8::from(pressed(self.sharp.as_ref().unwrap())) as f32,
            18 => self.placement.as_ref().unwrap().get_selected() as f32,
            19 => {
                let c = self.tint.as_ref().unwrap().get_color();
                (c.r * 255.).round() * 65536. + (c.g * 255.).round() * 256. + (c.b * 255.).round()
            }
            21 => self
                .directions
                .iter()
                .enumerate()
                .filter(|(i, b)| *i != 4 && b.get("button_pressed").to::<bool>())
                .map(|(i, _)| 1 << i)
                .sum::<i32>() as f32,
            20 => self.extras[0].read(),
            188 => self.extras[1].read(),
            _ => self.sections[id / 8 - 1].fields[id % 8].read(),
        }
    }
    fn set_parameter(&mut self, id: usize, v: f32) {
        match id {
            10 => check(self.sharp.as_mut().unwrap(), v > 0.5),
            18 => self.placement.as_mut().unwrap().select(v as i32),
            19 => {
                let rgb = v as u32;
                self.tint.as_mut().unwrap().set_color(Color::from_rgba8(
                    (rgb >> 16) as u8,
                    (rgb >> 8) as u8,
                    rgb as u8,
                    255,
                ));
            }
            21 => {
                for (i, b) in self.directions.iter_mut().enumerate() {
                    b.call(
                        "set_pressed_no_signal",
                        &[((v as i32) & (1 << i) != 0).to_variant()],
                    );
                }
            }
            20 => self.extras[0].write(v),
            188 => self.extras[1].write(v),
            _ => self.sections[id / 8 - 1].fields[id % 8].write(v),
        }
    }
    #[func]
    fn _outline_color(&mut self) {
        self._animated_value(self.parameter(19) as f64, 19);
    }
    #[func]
    fn _changed(&mut self, _v: Variant, id: i32) {
        self._animated_value(self.parameter(id as usize) as f64, id);
    }
    #[func]
    fn _reset(&mut self, mut f: Gd<DragField>, v: f64) {
        f.call("set_value_no_signal", &[v.to_variant()]);
        f.queue_redraw();
        if let Some((id, _)) = self
            .diamonds
            .iter()
            .find(|(_, b)| b.get_parent() == f.get_parent())
        {
            self.doc
                .as_mut()
                .unwrap()
                .bind_mut()
                .shader_key(*id, v as f32, false);
            self.refresh_keys();
        }
        self._preview();
    }
    #[func]
    fn _add_color(&mut self) {
        self.swatch(Color::WHITE);
        self._preview();
    }
    #[func]
    fn _sample(&mut self) {
        if let Some(mut d) = self.doc.clone() {
            let c = d.call("layer_palette", &[]).to();
            self.set_palette(c);
            self._preview();
        }
    }
    #[func]
    fn _remove_color(&mut self, event: Gd<InputEvent>, mut b: Gd<Button>) {
        if self.palette.len() <= 1 {
            return;
        }
        if let Ok(e) = event.try_cast::<InputEventMouseButton>() {
            if e.get("pressed").to::<bool>() && e.get("button_index").to::<i32>() == 2 {
                self.palette.retain(|p| p.instance_id() != b.instance_id());
                self.swatches.as_mut().unwrap().remove_child(&b);
                b.queue_free();
                self._preview();
            }
        }
    }
    #[func]
    fn _preview(&mut self) {
        if !self.editing {
            return;
        }
        self.refresh_panels();
        let mut d = self.doc.clone().unwrap();
        if pressed(&self.sections[CUSTOM].toggle) {
            let selected = self.picker.as_ref().unwrap().get_selected() as usize;
            if let Some(p) = self.available.get(selected) {
                d.bind_mut().stage_pack_shader(p.clone());
            }
        }
        let px = &self.sections[0];
        let outline = &self.sections[1];
        let mut c = self.tint.as_ref().unwrap().get_color();
        c.a = outline.fields[1].read() / 100.;
        d.call(
            "preview_shaders",
            &[
                self.group.to_variant(),
                (if pressed(&px.toggle) {
                    px.fields[0].read() as i32
                } else {
                    0
                })
                .to_variant(),
                (if pressed(&outline.toggle) {
                    outline.fields[0].read() as i32
                } else {
                    0
                })
                .to_variant(),
                self.placement.as_ref().unwrap().get("selected"),
                c.to_variant(),
                pressed(self.sharp.as_ref().unwrap()).to_variant(),
                (px.fields[1].read() as i32).to_variant(),
            ],
        );
        if pressed(&self.sections[2].toggle) && self.palette.is_empty() {
            let colors = d.call("layer_palette", &[]).to();
            self.set_palette(colors);
        }
        let mut zooms = [100., 150.];
        let mut data = PackedFloat32Array::new();
        for (i, s) in self.sections.iter().enumerate().skip(2) {
            if !pressed(&s.toggle) {
                continue;
            }
            data.push((i - 2) as f32);
            data.push(0.);
            for j in 0..4 {
                let mut v = s.fields.get(j).map(Value::read).unwrap_or(0.);
                if j == 3 && matches!(i, 4 | 22) {
                    let k = usize::from(i == 22);
                    if let Some((_, angle, zoom)) = self.lenses[k].filter(|p| p.0 == v) {
                        v = angle;
                        zooms[k] = zoom;
                    } else {
                        let angle = (2. * (18. / v).atan().to_degrees()).clamp(15., 130.);
                        zooms[k] = 100. * v / 18. * (angle.to_radians() * 0.5).tan();
                        v = angle;
                    }
                }
                data.push(v);
            }
        }
        let palette = if pressed(&self.sections[2].toggle) {
            self.colors()
        } else {
            PackedColorArray::new()
        };
        d.call(
            "preview_filters",
            &[0i32.to_variant(), data.to_variant(), palette.to_variant()],
        );
        let mut params = [0f32; 32];
        let mut bits = 0;
        for (i, b) in self.directions.iter().enumerate() {
            if i != 4 && b.get("button_pressed").to::<bool>() {
                bits |= 1 << i;
            }
        }
        params[0] = bits as f32;
        params[2..4].copy_from_slice(&zooms);
        for (i, e) in self.extras.iter().enumerate() {
            params[[1, 4][i]] = e.read();
        }
        for (i, s) in self.sections.iter().enumerate() {
            if i < CUSTOM {
                params[5 + i] = s.rank as f32;
            }
        }
        let mut packed = PackedFloat32Array::new();
        for v in params {
            packed.push(v);
        }
        let gradient = &self.sections[GRADIENT];
        if d.bind().has_gradient_data() {
            for field in &gradient.fields[4..] {
                packed.push(field.read());
            }
            if !pressed(&gradient.toggle) {
                for field in &gradient.fields[..4] {
                    packed.push(field.read());
                }
            }
        }
        if pressed(&self.sections[TILE].toggle) {
            packed.resize(40);
            for field in &self.sections[TILE].fields[4..] {
                packed.push(field.read());
            }
        }
        if pressed(&self.sections[CUSTOM].toggle) {
            packed.resize(44);
            packed.push(self.sections[CUSTOM].rank as f32);
        }
        if pressed(&self.sections[REVOLVE].toggle) {
            packed.resize(45);
            packed.push(self.sections[REVOLVE].rank as f32);
            for field in &self.sections[REVOLVE].fields[4..] {
                packed.push(field.read());
            }
        }
        d.call("stage_params", &[packed.to_variant()]);
        self.canvas.clone().unwrap().call("reload_document", &[]);
    }
    #[func]
    fn _apply(&mut self, i: i32) {
        self._preview();
        self.doc.as_mut().unwrap().bind_mut().commit_action();
        let mut d = self.doc.clone().unwrap();
        let ok = if i < 2 {
            d.call(
                "apply_shader",
                &[self.group.to_variant(), (i == 0).to_variant()],
            )
        } else {
            d.call(
                "apply_filter",
                &[self.group.to_variant(), (i - 2).to_variant()],
            )
        }
        .to::<bool>();
        if ok {
            self.base_mut().call_deferred("hide", &[]);
        } else {
            self.hint
                .as_mut()
                .unwrap()
                .set_text("Show at least one group member before applying.");
        }
    }
    #[func]
    fn _finish(&mut self) {
        if !self.editing || self.base().get("visible").to::<bool>() {
            return;
        }
        self.editing = false;
        let mut flags = self.pages.as_ref().unwrap().get("current_tab").to::<i32>() << 26;
        for (i, s) in self.sections.iter().enumerate() {
            if s.open {
                flags |= open_bit(i);
            }
        }
        let mut d = self.doc.clone().unwrap();
        d.call("remember_sections", &[flags.to_variant()]);
        d.call("commit_action", &[]);
        self.canvas.clone().unwrap().call("reload_document", &[]);
        self.base().get_parent().unwrap().call("refresh", &[]);
    }
}

pub(crate) fn choices(id: usize) -> &'static [&'static str] {
    match id {
        10 => &["Off", "On"],
        18 => &["Outer", "Inner", "Center"],
        _ => match id
            .checked_div(8)
            .and_then(|n| n.checked_sub(3))
            .and_then(|i| SPECS.get(i))
            .and_then(|s| s.1.get(id % 8))
        {
            Some(Field::Choice(_, choices)) => choices,
            _ => &[],
        },
    }
}
