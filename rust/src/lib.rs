mod formula;
use godot::prelude::*;

mod lab_color;
mod lab_picker;

mod paint_canvas;
mod paint_document;
mod paint_main;
mod paint_surface;
mod stroke;
mod tools;
mod tools_menu;

mod drag_field;
mod fill_preview;

struct PaintExtension;

#[gdextension]
unsafe impl ExtensionLibrary for PaintExtension {}

pub(crate) const MAX_DIMENSION: i32 = 8192;

mod layer_button;

mod color_swatch;

mod eyedropper;

mod api_images;

mod studio;

mod shaders;
