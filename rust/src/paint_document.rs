mod animation;
mod generators;
mod smart;
pub(crate) use animation::{PoseKey, REST};
pub(crate) use animation::{corners as shape_corners, project as shape_project};
mod clipboard;
mod plugins;
mod studio;
mod tile;
mod revolve;
pub(crate) use clipboard::LayerClip;
mod composite;
mod effects;
mod render_cache;
use effects::Effects;
mod colors;
mod filters;
mod folders;
pub(crate) mod gradient;
mod history;
mod layers;
mod masks;
mod pixels;
mod shapes;
pub(crate) mod text;
mod thumbnail;
use filters::Filters;
use godot::classes::RefCounted;
use godot::prelude::*;

use crate::paint_surface::composite_pixel;

use crate::fill_preview::Rows;
use std::sync::Arc;

const W: usize = 1024;
const H: usize = 768;

const MAX_HISTORY: usize = 128;

#[derive(Clone, PartialEq)]
struct Layer {
    options: studio::Options,
    filters: Filters,
    fx: Effects,
    folder: bool,
    collapsed: bool,
    clipped: bool,
    extra: bool,
    depth: usize,
    blend: usize,
    name: String,
    visible: bool,
    opacity: f32,
    // History snapshots share the row table and all unchanged rows.
    pixels: Rows,
}

#[derive(Clone, PartialEq, Default)]
struct State {
    time: animation::Timing,
    groups: Vec<animation::FrameGroup>,
    mod_data: std::collections::BTreeMap<String, Arc<[u8]>>,
    revision: u64,
    layers: Vec<Layer>,
    selected: usize,
}

#[derive(GodotClass)]
#[class(base = RefCounted, init)]
pub struct PaintDocument {
    width: usize,
    height: usize,
    state: State,
    mask_cache: std::cell::RefCell<Option<masks::Surface>>,
    render_cache: std::cell::RefCell<Vec<render_cache::Entry>>,
    undo: Vec<HistoryEntry>,
    redo: Vec<HistoryEntry>,
    #[var]
    pub(crate) export_settings: GString,
    pub(crate) selection_mask: Arc<Vec<u8>>,
    pending: Option<State>,
    checkpoint: Option<State>,
    base: Base<RefCounted>,
}

fn layer(name: String, white: bool, width: usize, height: usize) -> Layer {
    Layer {
        options: Default::default(),
        filters: Filters::default(),
        fx: Effects::default(),
        folder: false,
        collapsed: false,
        clipped: false,
        extra: false,
        depth: 0,
        blend: 0,
        name,
        visible: true,
        opacity: 1.0,
        pixels: Arc::new(vec![
            Arc::from(vec![if white { 255 } else { 0 }; width * 4]);
            height
        ]),
    }
}

fn bounds(rect: Rect2i, width: usize, height: usize) -> Option<(usize, usize, usize, usize)> {
    let x0 = rect.position.x.clamp(0, width as i32) as usize;
    let y0 = rect.position.y.clamp(0, height as i32) as usize;

    let x1 = rect
        .position
        .x
        .saturating_add(rect.size.x)
        .clamp(0, width as i32) as usize;

    let y1 = rect
        .position
        .y
        .saturating_add(rect.size.y)
        .clamp(0, height as i32) as usize;

    if x0 >= x1 || y0 >= y1 {
        None
    } else {
        Some((x0, y0, x1, y1))
    }
}

#[godot_api]
impl PaintDocument {
    #[func]
    pub fn initialize(&mut self) {
        self.initialize_size(W as i32, H as i32, true);
    }

    #[func]
    pub fn initialize_size(&mut self, width: i32, height: i32, white: bool) {
        self.width = width.clamp(1, crate::MAX_DIMENSION) as usize;
        self.height = height.clamp(1, crate::MAX_DIMENSION) as usize;

        self.render_cache.get_mut().clear();
        self.mask_cache.get_mut().take();
        self.export_settings = GString::new();
        self.selection_mask = Arc::default();
        self.checkpoint = None;
        self.undo.clear();
        self.redo.clear();
        self.pending = None;

        let mut layers = Vec::new();

        if white {
            layers.push(layer("Background".into(), true, self.width, self.height));
        }

        layers.push(layer("Paint".into(), false, self.width, self.height));

        let selected = layers.len() - 1;

        self.state = State {
            time: Default::default(),
            groups: vec![],
            mod_data: Default::default(),
            layers,
            selected,
            revision: 0,
        };
    }

    #[func]
    pub fn document_width(&self) -> i32 {
        self.width as i32
    }

    #[func]
    pub fn document_height(&self) -> i32 {
        self.height as i32
    }
}
pub(crate) mod project;

// Selection-only steps leave layers, animation and the active layer untouched.
struct HistoryEntry {
    state: Option<State>,
    mask: Arc<Vec<u8>>,
}

pub(crate) struct History {
    checkpoint: Option<State>,
    undo: Vec<HistoryEntry>,
    redo: Vec<HistoryEntry>,
}

pub(crate) const BLENDS: [&str; 9] = [
    "Normal",
    "Multiply",
    "Screen",
    "Overlay",
    "Darken",
    "Lighten",
    "Difference",
    "Linear Dodge",
    "Hard Light",
];
