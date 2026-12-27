mod actions;
mod cursor;
mod fill;
pub(crate) mod guides;
mod loupe;
mod mask;
mod modify;
mod navigator;
mod painting;
mod pointer;
pub(crate) mod selection;
mod similar;
mod tiles;
mod tolerance;
pub(crate) mod transform;
mod transform_math;
mod view;
pub(crate) mod warp;
use godot::classes::{
    Control, IControl, Image, ImageTexture, Input, InputEvent, InputEventMouseButton,
    InputEventMouseMotion,
};
use selection::*;
use warp::*;

use godot::classes::image::Format;
use godot::global::{Error, Key, MouseButton};
use godot::prelude::*;

use crate::drag_field::DragField;
use crate::fill_preview::FillPreview;
use crate::paint_document::PaintDocument;
use crate::paint_surface::PaintSurface;

const DEFAULT_WIDTH: i32 = 1024;
const DEFAULT_HEIGHT: i32 = 768;
const TILE: i32 = 256;
// Leave room for the floating tools in fit mode only.
const FIT_TOOLS_INSET: f32 = 68.0;

use crate::tools::*;

const BLACK: Color = Color::from_rgba(0.0, 0.0, 0.0, 1.0);
const WHITE: Color = Color::from_rgba(1.0, 1.0, 1.0, 1.0);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Interaction {
    None,
    Paint,
    Select,
    Warp,
    Size,
    Softness,
    Pick,
    Lasso,
    Pan,
    MiddlePan,
    Gradient,
    Navigate,
    Zoom,
}

impl Interaction {
    fn is_stroke(self) -> bool {
        matches!(self, Self::Paint)
    }

    fn uses_left(self) -> bool {
        matches!(
            self,
            Self::Paint
                | Self::Select
                | Self::Warp
                | Self::Pick
                | Self::Lasso
                | Self::Gradient
                | Self::Pan
                | Self::Navigate
                | Self::Zoom
                | Self::Size
                | Self::Softness
        )
    }
}

#[derive(Clone)]
enum Tile {
    Solid(Color),
    Texture(Gd<ImageTexture>),
}

#[derive(GodotClass)]
#[class(base = Control)]
pub struct PaintCanvas {
    #[var]
    pub document: Gd<PaintDocument>,

    #[var]
    pub brush_color: Color,

    #[var]
    pub brush_size: f32,
    pub(crate) pack_tips: Vec<crate::stroke::Tip>,
    pub(crate) tip: crate::stroke::Tip,
    pub(crate) perspective_preview: bool,
    pub(crate) sizes: ToolSizes,

    #[var]
    pub brush_softness: f32,

    #[var]
    pub fill_tolerance: f32,

    #[var(get, set = set_tool)]
    pub tool: i32,

    pub(crate) selection: Selection,
    warp_last: Vector2,

    checker: Option<Gd<ImageTexture>>,
    surface: Gd<PaintSurface>,

    width: i32,
    height: i32,
    cols: i32,
    rows: i32,

    tolerance: Option<tolerance::Tolerance>,

    textures: Vec<Option<Tile>>,
    dirty_tiles: Vec<bool>,

    canvas_rect: Rect2,

    right_inset: f32,
    view_scale: f32,
    pub(crate) axis: Option<guides::Axis>,
    guide_drag: u8,
    pub(crate) repeats: u8,
    grid: Vector2i,
    pixel_art: bool,
    pencil: bool,
    pencil_cursor: Option<cursor::PencilCursor>,
    pub(crate) mask_paint: bool,
    pub(crate) mask_solo: bool,
    mask_index: i32,
    smoothing: f32,
    pub(crate) ink_min: f32,
    ink_time: std::time::Instant,
    ink_speed: f32,
    filtered: Vector2,
    mirrored: bool,
    view_offset: Vector2,
    #[var]
    pub(crate) gradient_data: PackedByteArray,
    zoom_anchor: Vector2,
    navigator_grab: Vector2,
    fit_view: bool,
    previous_size: Vector2,

    transform: Option<transform::Transform>,
    interaction: Interaction,

    mouse_position: Vector2,
    adjust_origin: Vector2,

    lasso: Vec<Vector2>,

    initialized: bool,

    base: Base<Control>,
}

#[godot_api]
impl IControl for PaintCanvas {
    fn init(base: Base<Control>) -> Self {
        Self {
            document: PaintDocument::new_gd(),
            surface: PaintSurface::new_gd(),

            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
            cols: (DEFAULT_WIDTH + TILE - 1) / TILE,
            rows: (DEFAULT_HEIGHT + TILE - 1) / TILE,

            tolerance: None,

            brush_color: BLACK,
            pack_tips: vec![],
            tip: Default::default(),
            perspective_preview: true,
            brush_size: DEFAULT_SIZES[BRUSH as usize],
            sizes: DEFAULT_SIZES,
            brush_softness: 0.25,
            fill_tolerance: 12.0,

            checker: None,
            tool: BRUSH,
            selection: Selection::default(),
            warp_last: Vector2::ZERO,

            textures: Vec::new(),
            dirty_tiles: Vec::new(),

            canvas_rect: Rect2::default(),

            right_inset: 328.0,
            view_scale: 1.0,
            axis: None,
            guide_drag: 0,
            repeats: 0,
            grid: Vector2i::ZERO,
            pixel_art: false,
            pencil: false,
            pencil_cursor: None,
            mask_paint: false,
            mask_solo: false,
            mask_index: -1,
            smoothing: 0.,
            ink_min: 0.22,
            ink_time: std::time::Instant::now(),
            ink_speed: 0.,
            filtered: Vector2::ZERO,
            mirrored: false,
            view_offset: Vector2::ZERO,
            gradient_data: PackedByteArray::new(),
            zoom_anchor: Vector2::ZERO,
            navigator_grab: Vector2::ZERO,
            fit_view: true,
            previous_size: Vector2::ZERO,

            transform: None,
            interaction: Interaction::None,

            mouse_position: Vector2::ZERO,
            adjust_origin: Vector2::ZERO,

            lasso: Vec::new(),

            initialized: false,

            base,
        }
    }

    fn ready(&mut self) {
        if self.base().is_inside_tree() {
            Input::singleton().set_use_accumulated_input(false);
            Self::install_zoom_cursor();

            self.initialized = true;

            self.new_document(DEFAULT_WIDTH, DEFAULT_HEIGHT, true);
        }
    }

    fn process(&mut self, delta: f64) {
        if !self.initialized {
            return;
        }

        let size = self.base().get_size();

        if size != self.previous_size {
            self.resize_canvas();
        }

        let input = Input::singleton();

        if self.interaction == Interaction::MiddlePan
            && !input.is_mouse_button_pressed(MouseButton::MIDDLE)
        {
            self.interaction = Interaction::None;
        }
        if self.guide_drag != 0 && !input.is_mouse_button_pressed(MouseButton::LEFT) {
            self.guide_drag = 0;
        }
        if self.interaction.uses_left() && !input.is_mouse_button_pressed(MouseButton::LEFT) {
            self.finish_interaction();
        }

        if self.interaction.is_stroke() {
            self.sync_stroke();
        }

        self.update_mouse_cursor(&input);
        self.update_tolerance();

        self.update_tiles();
        self.animate_selection(delta);

        let mouse = self.base().get_local_mouse_position();

        if mouse != self.mouse_position {
            self.mouse_position = mouse;
            self.base_mut().queue_redraw();
        }
    }

    fn gui_input(&mut self, event: Gd<InputEvent>) {
        if !self.initialized {
            return;
        }

        if let Ok(button) = event.clone().try_cast::<InputEventMouseButton>() {
            self.mouse_button(button);
            return;
        }

        if let Ok(motion) = event.try_cast::<InputEventMouseMotion>() {
            self.mouse_motion(motion);
        }
    }

    fn draw(&mut self) {
        let size = self.base().get_size();

        let background = Rect2::new(Vector2::ZERO, size);

        self.base_mut()
            .draw_rect(background, Color::from_rgba(0.09, 0.09, 0.09, 1.0));

        if !self.initialized {
            return;
        }

        let canvas = self.canvas_rect;

        self.draw_transparency_grid();

        if self.transform.is_some() {
            self.draw_transform();
            return;
        }
        self.draw_repeats();
        self.draw_tiles(canvas, self.view_scale);
        if self.grid.x > 0 || self.view_scale >= 8.0 && !self.pixel_art {
            self.draw_pixel_grid();
        }

        self.draw_selection();
        self.draw_guide();
        if self.interaction == Interaction::Gradient {
            let (a, b) = (self.zoom_anchor, self.mouse_position);
            self.base_mut()
                .draw_line_ex(a, b, Color::BLACK)
                .width(3.)
                .done();
            self.base_mut().draw_line(a, b, Color::WHITE);
            for p in [a, b] {
                self.base_mut().draw_circle(p, 4., Color::WHITE);
            }
        }

        match self.interaction {
            Interaction::Size | Interaction::Softness => {
                self.draw_adjustment();
            }

            Interaction::Lasso => {
                self.draw_lasso();
            }

            _ => {
                let p = self.mouse_position;

                if !self.base().has_meta("art_active")
                    && self.base().get_default_cursor_shape()
                        == godot::classes::control::CursorShape::ARROW
                    && self.canvas_rect.contains_point(p)
                    && matches!(
                        self.tool,
                        PAINT_MASK | BRUSH | BLUR | SMEAR | ERASER | PUSH..=CCW
                    )
                {
                    self.draw_cursor(p);
                }
            }
        }
        if self.use_loupe() {
            self.draw_loupe();
        } else if let Some(nav) = self.navigator() {
            self.draw_navigator(&nav);
        }
    }
}

#[godot_api]
impl PaintCanvas {
    #[func]
    fn get_tool(&self) -> i32 {
        self.tool
    }

    pub(crate) fn tool_sizes(&self) -> ToolSizes {
        let mut sizes = self.sizes;
        sizes[self.tool as usize] = self.brush_size;
        sizes
    }

    #[func]
    pub(crate) fn set_tool(&mut self, tool: i32) {
        if crate::tools::valid(tool) {
            self.sizes[self.tool as usize] = self.brush_size;
            self.tool = tool;
            self.brush_size = self.sizes[tool as usize];
        }
    }

    #[signal]
    fn color_picked(color: Color);

    #[signal]
    fn document_changed();
}

impl PaintCanvas {
    fn emit_document_changed(&mut self) {
        self.base_mut().call_deferred(
            "emit_signal",
            &[StringName::from("document_changed").to_variant()],
        );
    }
}
