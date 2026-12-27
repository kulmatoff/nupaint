mod clipboard;
mod files;
mod icons;
mod layer_actions;
mod new_file;
mod rename;
mod setup;
mod shortcuts;
mod sidebar;
mod toolbar;
mod workspace;
use godot::classes::image::Format;
use godot::classes::{
    Button, CheckButton, ConfirmationDialog, Control, FileDialog, IControl, InputEvent,
    InputEventKey, Label, LineEdit, MenuButton, TextEdit,
};
use godot::classes::{Image, ImageTexture, OptionButton};
use new_file::FILE_PRESETS;
use workspace::{Tab, filename, is_project};

use godot::global::{Error, Key};
use godot::prelude::*;

use godot::classes::InputEventMouseButton;
use godot::global::MouseButton;

use crate::lab_picker::LabPicker;
use crate::paint_canvas::{PaintCanvas, selection::*, warp::*};
use crate::paint_document::project::Project;
use std::path::Path;

#[derive(GodotClass)]
#[class(base = Control)]
pub struct PaintMain {
    clipboard: Option<clipboard::Clipboard>,
    quitting: bool,
    elapsed: f64,
    recovery: Vec<workspace::Backup>,
    tabs: Vec<Tab>,
    closing: bool,
    recent: Option<Gd<godot::classes::PopupMenu>>,
    active: usize,
    next_project: usize,
    dropped: Vec<String>,
    drop_choice: Option<Gd<Button>>,
    layer_focus: bool,
    compact: bool,
    opacity_drag: Option<i32>,
    rename_index: Option<i32>,
    eye_open: Option<Gd<ImageTexture>>,
    eye_closed: Option<Gd<ImageTexture>>,
    base: Base<Control>,
}

#[godot_api]
impl IControl for PaintMain {
    fn init(base: Base<Control>) -> Self {
        Self {
            clipboard: None,
            quitting: false,
            elapsed: 0.,
            recovery: Vec::new(),
            tabs: vec![Tab::new("Project 1".into(), None)],
            closing: false,
            recent: None,
            active: 0,
            next_project: 2,
            dropped: Vec::new(),
            drop_choice: None,
            layer_focus: false,
            compact: false,
            opacity_drag: None,
            rename_index: None,
            eye_open: None,
            eye_closed: None,
            base,
        }
    }

    fn ready(&mut self) {
        self.setup();
        self.mark_saved();
        self.setup_recovery();
    }
    fn process(&mut self, _delta: f64) {
        self.track_edits();
        self.elapsed += _delta;
        if self.elapsed >= 60. {
            self.elapsed = 0.;
            self.backup_now();
        }
    }

    fn input(&mut self, event: Gd<InputEvent>) {
        self.handle_input(event);
    }
}

#[godot_api]
impl PaintMain {
    #[func]
    fn color_changed(&mut self, color: Color) {
        self.canvas().bind_mut().brush_color = color;
    }

    #[func]
    fn undo(&mut self) {
        self.canvas().bind_mut().undo();
        self.refresh();
    }

    #[func]
    fn redo(&mut self) {
        self.canvas().bind_mut().redo();
        self.refresh();
    }
}

impl PaintMain {
    fn canvas(&self) -> Gd<PaintCanvas> {
        self.base().get_node_as("%PaintCanvas")
    }

    fn picker(&self) -> Gd<LabPicker> {
        self.base().get_node_as("%LabPicker")
    }

    fn consume_input(&mut self) {
        if let Some(mut viewport) = self.base().get_viewport() {
            viewport.set_input_as_handled();
        }
    }
}
