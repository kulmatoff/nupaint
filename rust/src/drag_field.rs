use godot::classes::{
    IRange, InputEvent, InputEventKey, InputEventMouseButton, InputEventMouseMotion, LineEdit,
    Range,
};

use godot::classes::control::{CursorShape, FocusMode, MouseFilter};

use godot::global::{Key, MouseButton};
use godot::prelude::*;

#[derive(GodotClass)]
#[class(base = Range)]
pub struct DragField {
    #[export]
    caption: GString,
    #[export]
    zero_label: GString,

    #[export]
    suffix: GString,

    #[export]
    precision: i32,

    #[export]
    sensitivity: f64,

    #[export]
    show_progress: bool,

    editor: Option<Gd<LineEdit>>,

    pressed: bool,
    dragging: bool,
    editing: bool,

    start_value: f64,
    accumulated_delta: f64,

    base: Base<Range>,
}

#[godot_api]
impl IRange for DragField {
    fn init(base: Base<Range>) -> Self {
        Self {
            caption: GString::new(),
            zero_label: GString::new(),
            suffix: GString::new(),
            precision: 2,
            sensitivity: 0.25,
            show_progress: false,

            editor: None,

            pressed: false,
            dragging: false,
            editing: false,

            start_value: 0.0,
            accumulated_delta: 0.0,

            base,
        }
    }

    fn ready(&mut self) {
        self.base_mut().set_focus_mode(FocusMode::NONE);

        self.base_mut().set_mouse_filter(MouseFilter::STOP);

        self.base_mut().set_default_cursor_shape(CursorShape::HSIZE);

        self.base_mut()
            .set_custom_minimum_size(Vector2::new(70.0, 28.0));

        let mut editor = LineEdit::new_alloc();

        editor.hide();

        editor.set_focus_mode(FocusMode::ALL);

        editor.set_mouse_filter(MouseFilter::STOP);

        editor.set_select_all_on_focus(true);

        let owner = self.to_gd();

        editor.connect("text_submitted", &owner.callable("submit_text"));

        editor.connect("focus_exited", &owner.callable("editor_focus_exited"));

        self.base_mut().add_child(&editor);

        self.editor = Some(editor);

        self.resize_editor();
    }

    fn process(&mut self, _delta: f64) {
        if self.dragging
            && !godot::classes::Input::singleton().is_mouse_button_pressed(MouseButton::LEFT)
        {
            self.pressed = false;
            self.dragging = false;
            godot::classes::Input::singleton()
                .set_mouse_mode(godot::classes::input::MouseMode::VISIBLE);
            self.emit_deferred("drag_finished");
            self.base_mut().queue_redraw();
        }
        if self.editing {
            self.resize_editor();
        }
    }

    fn value_changed(&mut self, _value: f64) {
        self.base_mut().queue_redraw();
    }

    fn input(&mut self, event: Gd<InputEvent>) {
        if !self.editing {
            return;
        }

        let Ok(key) = event.try_cast::<InputEventKey>() else {
            return;
        };

        if key.is_pressed() && key.get_keycode() == Key::ESCAPE {
            self.cancel_editing();

            if let Some(mut viewport) = self.base().get_viewport() {
                viewport.set_input_as_handled();
            }
        }
    }

    fn gui_input(&mut self, event: Gd<InputEvent>) {
        if self.editing {
            return;
        }

        if let Ok(button) = event.clone().try_cast::<InputEventMouseButton>() {
            self.handle_button(button);
            return;
        }

        if let Ok(motion) = event.try_cast::<InputEventMouseMotion>() {
            self.handle_motion(motion);
        }
    }

    fn draw(&mut self) {
        let size = self.base().get_size();

        let rect = Rect2::new(Vector2::ZERO, size);

        let background = if self.dragging {
            Color::from_rgba(0.23, 0.23, 0.23, 1.0)
        } else {
            Color::from_rgba(0.16, 0.16, 0.16, 1.0)
        };

        self.base_mut().draw_rect(rect, background);

        if self.show_progress {
            let min = self.base().get_min();
            let max = self.base().get_max();
            let value = self.base().get_value();

            let ratio = if max > min {
                ((value - min) / (max - min)).clamp(0.0, 1.0) as f32
            } else {
                0.0
            };

            let progress = Rect2::new(Vector2::ZERO, Vector2::new(size.x * ratio, size.y));

            self.base_mut()
                .draw_rect(progress, Color::from_rgba(0.29, 0.29, 0.29, 1.0));
        }

        if self.editing {
            return;
        }

        let Some(font) = self.base().get_theme_default_font() else {
            return;
        };

        let font_size = self.base().get_theme_default_font_size();

        let baseline = size.y * 0.5
            + (font.get_ascent_ex().font_size(font_size).done()
                - font.get_descent_ex().font_size(font_size).done())
                * 0.5;

        let value = self.base().get_value();

        let precision = self.precision.clamp(0, 8) as usize;

        let number = if value == 0. && !self.zero_label.is_empty() {
            self.zero_label.clone()
        } else {
            GString::from(format!("{:.*}{}", precision, value, self.suffix).as_str())
        };

        let caption = self.caption.clone();

        let text_color = Color::from_rgba(0.9, 0.9, 0.9, 1.0);

        if caption.is_empty() {
            self.base_mut()
                .draw_string_ex(&font, Vector2::new(0.0, baseline), &number)
                .alignment(godot::global::HorizontalAlignment::CENTER)
                .width(size.x)
                .font_size(font_size)
                .modulate(text_color)
                .done();
        } else {
            let room = size.x
                - 24.
                - font
                    .get_string_size_ex(&number)
                    .font_size(font_size)
                    .done()
                    .x;
            if room > 0. {
                self.base_mut()
                    .draw_string_ex(&font, Vector2::new(8.0, baseline), &caption)
                    .width(room)
                    .font_size(font_size)
                    .modulate(text_color)
                    .done();
            }
            self.base_mut()
                .draw_string_ex(&font, Vector2::new(0.0, baseline), &number)
                .alignment(godot::global::HorizontalAlignment::RIGHT)
                .width(size.x - 8.0)
                .font_size(font_size)
                .modulate(text_color)
                .done();
        }
    }
}

#[godot_api]
impl DragField {
    #[signal]
    fn editing_started();

    #[signal]
    fn editing_finished();

    #[signal]
    fn drag_started();

    #[signal]
    fn drag_finished();

    #[func]
    fn submit_text(&mut self, text: GString) {
        if !self.editing {
            return;
        }

        if let Ok(value) = text.to_string().trim().replace('−', "-").parse::<f64>() {
            if value.is_finite() {
                self.base_mut().set_value(value);
            }
        }

        self.close_editor();
    }

    #[func]
    fn editor_focus_exited(&mut self) {
        if !self.editing {
            return;
        }

        let text = self.editor.as_ref().map(|editor| editor.get_text());

        if let Some(text) = text {
            self.submit_text(text);
        } else {
            self.close_editor();
        }
    }

    #[func]
    pub fn cancel_editing(&mut self) {
        if self.editing {
            self.close_editor();
        }
    }

    #[func]
    pub fn is_editing(&self) -> bool {
        self.editing
    }
}

impl DragField {
    fn handle_button(&mut self, event: Gd<InputEventMouseButton>) {
        if event.get_button_index() != MouseButton::LEFT {
            return;
        }

        if event.is_pressed() {
            if event.is_double_click() {
                self.pressed = false;
                self.dragging = false;

                self.open_editor();

                self.base_mut().accept_event();

                return;
            }

            self.pressed = true;

            self.start_value = self.base().get_value();

            self.accumulated_delta = 0.0;

            self.base_mut().accept_event();

            return;
        }

        if self.pressed {
            self.pressed = false;

            if self.dragging {
                self.dragging = false;
                godot::classes::Input::singleton()
                    .set_mouse_mode(godot::classes::input::MouseMode::VISIBLE);
                self.emit_deferred("drag_finished");
            }

            self.base_mut().queue_redraw();
            self.base_mut().accept_event();
        }
    }

    fn handle_motion(&mut self, event: Gd<InputEventMouseMotion>) {
        if !self.pressed {
            return;
        }

        let dx = event.get_screen_relative().x as f64;

        if !self.dragging && dx != 0.0 {
            self.dragging = true;
            godot::classes::Input::singleton()
                .set_mouse_mode(godot::classes::input::MouseMode::CAPTURED);
            self.emit_deferred("drag_started");
        }

        let multiplier = if event.is_shift_pressed() { 0.1 } else { 1.0 };

        self.accumulated_delta += dx * self.sensitivity * multiplier;

        let value = self.start_value + self.accumulated_delta;

        self.base_mut().set_value(value);

        self.base_mut().queue_redraw();
        self.base_mut().accept_event();
    }

    fn resize_editor(&mut self) {
        let size = self.base().get_size();

        if let Some(editor) = self.editor.as_mut() {
            editor.set_position(Vector2::ZERO);
            editor.set_size(size);
        }
    }

    fn open_editor(&mut self) {
        if self.editing {
            return;
        }

        let value = self.base().get_value();

        let precision = self.precision.clamp(0, 8) as usize;

        let text = GString::from(format!("{:.*}", precision, value).as_str());

        self.editing = true;

        self.resize_editor();

        if let Some(editor) = self.editor.as_mut() {
            editor.set_text(&text);
            editor.show();
            editor.grab_focus();
            editor.select_all();
        }

        self.emit_deferred("editing_started");

        self.base_mut().queue_redraw();
    }

    fn close_editor(&mut self) {
        self.editing = false;

        if let Some(editor) = self.editor.as_mut() {
            editor.call_deferred("release_focus", &[]);
            editor.call_deferred("hide", &[]);
        }

        self.emit_deferred("editing_finished");

        self.base_mut().queue_redraw();
    }

    fn emit_deferred(&mut self, name: &str) {
        self.base_mut()
            .call_deferred("emit_signal", &[StringName::from(name).to_variant()]);
    }
}
