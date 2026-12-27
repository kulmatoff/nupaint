mod channels;
mod controls;
pub(crate) const MODES: [&str; 6] = ["CIELAB", "CIELCh", "RGB", "CMYK", "HSV", "HSL"];
mod harmony;
mod palette;
mod swatches;
mod wheel;
use godot::classes::{
    Button, ColorRect, ConfigFile, ConfirmationDialog, Container, Control, IVBoxContainer, Image,
    ImageTexture, Input, InputEvent, InputEventMouseButton, InputEventMouseMotion, Label,
    MenuButton, OptionButton, Range, StyleBoxFlat, TextureRect, VBoxContainer,
};

use godot::classes::control::FocusMode;
use godot::classes::image::Format;
use godot::global::{Error, MouseButton};
use godot::prelude::*;

use crate::lab_color::LabColor;

const PLANE_SIZE: i32 = 256;
const STRIP_WIDTH: i32 = 256;
const STRIP_HEIGHT: i32 = 16;

const AB_MIN: f32 = -128.0;
const AB_MAX: f32 = 127.0;
const MAX_CHROMA: f32 = 150.0;

const MAX_SWATCHES: usize = 120;
const PALETTE_PATH: &str = "user://saved_colors.cfg";

#[derive(GodotClass)]
#[class(base = VBoxContainer)]
pub struct LabPicker {
    mode: i32,

    lab: Vector3,
    lch: Vector3,
    selected_color: Color,

    plane_texture: Option<Gd<ImageTexture>>,
    strip_texture: Option<Gd<ImageTexture>>,

    plane_dragging: bool,
    strip_dragging: bool,

    plane_dirty: bool,
    strip_dirty: bool,
    harmony_dirty: bool,

    updating_controls: bool,
    initialized: bool,

    saved_colors: Vec<Color>,
    harmony_colors: Vec<Color>,

    base: Base<VBoxContainer>,
}

#[godot_api]
impl IVBoxContainer for LabPicker {
    fn init(base: Base<VBoxContainer>) -> Self {
        Self {
            mode: 1,

            lab: Vector3::new(50.0, 0.0, 0.0),
            lch: Vector3::new(50.0, 0.0, 0.0),

            selected_color: Color::BLACK,

            plane_texture: None,
            strip_texture: None,

            plane_dragging: false,
            strip_dragging: false,

            plane_dirty: true,
            strip_dirty: true,
            harmony_dirty: true,

            updating_controls: false,
            initialized: false,

            saved_colors: Vec::new(),
            harmony_colors: Vec::new(),

            base,
        }
    }

    fn ready(&mut self) {
        let owner = self.to_gd();
        if let Some(mut popup) = self.base().get_node_as::<MenuButton>("%Mode").get_popup() {
            for (i, name) in MODES.iter().enumerate() {
                popup.add_radio_check_item_ex(*name).id(i as i32).done();
            }
            popup.connect("id_pressed", &owner.callable("_on_mode_changed"));
        }
        self.setup_channels();
        let mut marker = self.marker();

        marker.connect("resized", &owner.callable("_on_marker_resized"));

        marker.connect("draw", &owner.callable("_draw_marker"));

        self.lab.x = self.range("%LSlider").get_value() as f32;

        self.initialized = true;

        self.sync_lch_from_lab();
        self.configure_mode();
        self.update_selection();

        self.load_palette();
        self.rebuild_saved_colors();

        self.refresh_textures();
        self.refresh_harmony();
    }

    fn process(&mut self, _delta: f64) {
        if !self.initialized {
            return;
        }

        if !Input::singleton().is_mouse_button_pressed(MouseButton::LEFT) {
            self.plane_dragging = false;
            self.strip_dragging = false;
        }

        if self.plane_dirty || self.strip_dirty {
            self.refresh_textures();
        }

        if self.harmony_dirty {
            self.refresh_harmony();
        }
    }
}

#[godot_api]
impl LabPicker {
    #[signal]
    fn color_changed(color: Color);

    #[func]
    pub fn get_selected_color(&self) -> Color {
        self.selected_color
    }

    #[func]
    fn _alpha(&mut self, value: f64) {
        self.selected_color.a = (value / 100.) as f32;
        self.update_preview();
        self.emit_color();
    }
    #[func]
    pub fn set_rgb_color(&mut self, color: Color) {
        if !self.initialized {
            return;
        }

        self.selected_color = color;

        self.lab = LabColor::rgb_to_lab(color);

        self.sync_lch_from_lab();
        self.sync_controls();
        self.update_preview();

        self.plane_dirty = true;
        self.strip_dirty = true;
        self.harmony_dirty = true;

        self.marker().queue_redraw();

        self.emit_color();
    }
}

impl LabPicker {
    fn range(&self, name: &str) -> Gd<Range> {
        self.base().get_node_as(name)
    }

    fn label(&self, name: &str) -> Gd<Label> {
        self.base().get_node_as(name)
    }

    fn plane(&self) -> Gd<TextureRect> {
        self.base().get_node_as("%ColorPlane")
    }

    fn strip(&self) -> Gd<TextureRect> {
        self.base().get_node_as("%LightnessStrip")
    }

    fn marker(&self) -> Gd<Control> {
        self.base().get_node_as("%Marker")
    }

    fn can_update(&self) -> bool {
        self.initialized && !self.updating_controls
    }

    fn update_selection(&mut self) {
        self.sync_controls();

        self.marker().queue_redraw();

        if !LabColor::is_in_gamut(self.lab.x, self.lab.y, self.lab.z) {
            let mut status = self.label("%StatusLabel");

            status.set_text("Outside sRGB gamut.\nPrevious brush color retained.");

            status.add_theme_color_override("font_color", Color::from_rgba(1.0, 0.65, 0.3, 1.0));

            return;
        }

        self.selected_color = Color {
            a: self.selected_color.a,
            ..LabColor::lab_to_rgb(self.lab.x, self.lab.y, self.lab.z)
        };

        self.update_preview();

        self.harmony_dirty = true;

        self.emit_color();
    }

    fn update_preview(&self) {
        self.range("%Alpha")
            .set_value_no_signal(self.selected_color.a as f64 * 100.);
        self.sync_channels();
        self.base()
            .get_node_as::<ColorRect>("%Preview")
            .set_color(self.selected_color);

        self.label("%HexLabel")
            .set_text(Self::hex(self.selected_color).as_str());

        let mut status = self.label("%StatusLabel");

        status.set_text("Inside sRGB gamut");

        status.add_theme_color_override("font_color", Color::from_rgba(0.65, 0.9, 0.7, 1.0));
    }

    fn emit_color(&mut self) {
        let color = self.selected_color;

        self.base_mut().call_deferred(
            "emit_signal",
            &[
                StringName::from("color_changed").to_variant(),
                color.to_variant(),
            ],
        );
    }
}
