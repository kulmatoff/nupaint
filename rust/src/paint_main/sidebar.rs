use super::*;
use crate::drag_field::DragField;
use crate::paint_document::PaintDocument;
use godot::classes::control::{FocusMode, SizeFlags};
use godot::classes::{HBoxContainer, ScrollContainer, StyleBoxFlat, VBoxContainer};
use godot::global::HorizontalAlignment;

impl PaintMain {
    pub(super) fn style_picker_scroll(&self) {
        let scroll = self.base().get_node_as::<ScrollContainer>("%ColorScroll");
        if let Some(mut bar) = scroll.get_v_scroll_bar() {
            for (state, gray) in [
                ("scroll", 0.11),
                ("scroll_focus", 0.11),
                ("grabber", 0.40),
                ("grabber_highlight", 0.64),
                ("grabber_pressed", 0.8),
            ] {
                let mut style = StyleBoxFlat::new_gd();
                style.set_content_margin_all(2.);
                style.set_corner_radius_all(2);
                style.set_bg_color(Color::from_rgb(gray, gray, gray));
                bar.add_theme_stylebox_override(state, &style);
            }
        }
    }

    pub(super) fn apply_sidebar_mode(&self) {
        let small = self.compact;
        self.canvas()
            .bind_mut()
            .set_right_inset(if small { 174. } else { 328. });
        let mut fold = self.base().get_node_as::<Button>("%FoldSidebar");
        fold.set_text(if small { "«" } else { "»" });
        fold.set_tooltip_text(if small {
            "Expand sidebar"
        } else {
            "Compact sidebar"
        });
        self.base()
            .get_node_as::<Control>("%Sidebar")
            .set_custom_minimum_size(Vector2::new(if small { 174. } else { 328. }, 0.));
        for name in ["%AddLayer", "%NewGroup", "%DeleteLayer"] {
            self.base().get_node_as::<Control>(name).set_visible(!small);
        }
        self.base()
            .get_node_as::<Label>("%LayerTitle")
            .set_text(if small { "Layers" } else { "LAYERS" });
        let mut scroll = self.base().get_node_as::<ScrollContainer>("%ColorScroll");
        self.base()
            .get_node_as::<Control>("%ColorCard")
            .set_v_size_flags(if small {
                SizeFlags::FILL
            } else {
                SizeFlags::EXPAND_FILL
            });
        scroll.set_custom_minimum_size(Vector2::new(0., if small { 300. } else { 0. }));
        let mut picker = self.picker();
        picker.set_custom_minimum_size(Vector2::new(if small { 130. } else { 280. }, 0.));
        for node in [
            "Options",
            "WheelRow/ColorPlane",
            "LightnessLabel",
            "LightnessStrip",
            "LRow/LValue",
            "StatusLabel",
            "SaveHarmony",
            "PaletteSeparator",
            "PaletteHeading",
            "PaletteButtons",
        ] {
            picker.get_node_as::<Control>(node).set_visible(!small);
        }
        picker
            .get_node_as::<Control>("WheelRow/ColorPlane")
            .set_custom_minimum_size(Vector2::splat(if small { 130. } else { 228. }));
        picker
            .get_node_as::<HBoxContainer>("WheelRow")
            .set_alignment(if small {
                godot::classes::box_container::AlignmentMode::CENTER
            } else {
                godot::classes::box_container::AlignmentMode::BEGIN
            });
        picker
            .get_node_as::<godot::classes::GridContainer>("SavedColors")
            .set_columns(if small { 3 } else { 6 });
        picker.bind().channel_visibility(small);
        scroll.set_v_scroll(0);
    }

    pub(super) fn rebuild_layers(&self, doc: &PaintDocument) {
        self.base()
            .get_node_as::<OptionButton>("%Blend")
            .select(doc.blend_mode() as i32);
        let mut list = self.base().get_node_as::<VBoxContainer>("%Layers");
        for mut child in list.get_children().iter_shared() {
            list.remove_child(&child);
            child.queue_free();
        }
        let owner = self.to_gd();
        let small = self.compact;
        let scene = load::<godot::classes::PackedScene>("res://scenes/layer_button.tscn");
        for index in (0..doc.layer_count()).rev() {
            let mut row = HBoxContainer::new_alloc();
            row.add_theme_constant_override("separation", if small { 2 } else { 4 });
            let active = doc.chosen(index as usize);
            let visible = doc.layer_visible(index);
            let name = doc.layer_name(index);
            let i = index as usize;
            row.set_visible(doc.row_visible(i));
            let mut button = scene.instantiate_as::<Button>();
            button.set("layer_index", &index.to_variant());
            button.set("folder", &doc.folder(i).to_variant());
            button.set("depth", &(doc.depth(i) as i32).to_variant());
            button.set("collapsed", &doc.collapsed(i).to_variant());
            let badge = doc.effect_badge(i);
            let clip = if doc.clipped(i) { "↳  " } else { "" };
            button.set_text(format!("{clip}{badge}{name}").as_str());
            button.set_tooltip_text(format!("{name} · Ctrl-click to toggle layer · Shift-click for range · Alt-click to select pixels · Alt-click the boundary below to clip · Double-click to rename").as_str());
            button.set_clip_text(true);
            button.set_text_alignment(HorizontalAlignment::LEFT);
            button.set_focus_mode(FocusMode::NONE);
            button.set_h_size_flags(SizeFlags::EXPAND_FILL);
            button.set_custom_minimum_size(Vector2::new(0., if small { 24. } else { 38. }));
            button.add_theme_font_size_override("font_size", if small { 12 } else { 14 });
            if !small && !doc.folder(i) && doc.layer_kind(index).is_empty() {
                let thumbnail = doc.layer_thumbnail(index);
                if let Some(image) =
                    Image::create_from_data(32, 32, false, Format::RGBA8, &thumbnail)
                {
                    if let Some(texture) = ImageTexture::create_from_image(&image) {
                        button.set_button_icon(&texture);
                    }
                }
            }
            if active {
                let mut style = StyleBoxFlat::new_gd();
                style.set_bg_color(Color::from_rgb(0.17, 0.34, 0.43));
                style.set_corner_radius_all(4);
                style.set_border_width_all(1);
                style.set_border_color(Color::from_rgb(0.35, 0.72, 0.9));
                style.set_content_margin_all(4.);
                for state in ["normal", "hover", "pressed"] {
                    button.add_theme_stylebox_override(state, &style);
                }
            }
            if !visible {
                button.add_theme_color_override("font_color", Color::from_rgb(0.58, 0.58, 0.58));
            }
            button.set("kind", &doc.layer_kind(index).to_variant());
            button.set("bypassed", &doc.bypassed(index).to_variant());
            button.connect(
                "gui_input",
                &owner.callable("name_input").bind(&[index.to_variant()]),
            );
            row.add_child(&button);
            button.call("configure_row", &[]);
            if doc.mask_flags(i) != 0 {
                let editing = index == doc.selected_layer() && self.canvas().bind().mask_paint;
                self.base()
                    .get_node_as::<godot::classes::Node>("LayerMasks")
                    .call(
                        "add_thumbnail",
                        &[
                            row.to_variant(),
                            index.to_variant(),
                            doc.mask_flags(i).to_variant(),
                            doc.mask_thumb(i).to_variant(),
                            editing.to_variant(),
                            small.to_variant(),
                        ],
                    );
            }

            let mut field = DragField::new_alloc();
            field.set("suffix", &GString::from("%").to_variant());
            field.set("precision", &0i32.to_variant());
            field.set("sensitivity", &1.0f64.to_variant());
            field.set_min(0.);
            field.set_max(100.);
            field.set_step(1.);
            field.set_value_no_signal((doc.opacity_at(index) * 100.) as f64);
            field.set_tooltip_text("Layer opacity · Drag left or right, or double-click to type");
            field.connect(
                "value_changed",
                &owner.callable("change_opacity").bind(&[index.to_variant()]),
            );
            for signal in ["drag_finished", "editing_finished"] {
                field.connect(signal, &owner.callable("finish_opacity"));
            }
            row.add_child(&field);
            let mut eye = Button::new_alloc();
            eye.set_focus_mode(FocusMode::NONE);
            eye.set_flat(true);
            eye.set_tooltip_text(if visible { "Hide layer" } else { "Show layer" });
            if let Some(icon) = if visible {
                &self.eye_open
            } else {
                &self.eye_closed
            } {
                eye.set_button_icon(icon);
            }
            if small {
                let mut style = StyleBoxFlat::new_gd();
                style.set_content_margin_all(1.);
                style.set_draw_center(false);
                for state in ["normal", "hover", "pressed"] {
                    eye.add_theme_stylebox_override(state, &style);
                }
            }
            eye.connect(
                "pressed",
                &owner
                    .callable("layer_eye_clicked")
                    .bind(&[index.to_variant()]),
            );
            row.add_child(&eye);
            button.call("add_fx", &[]);
            let mut editor = LineEdit::new_alloc();
            editor.set_name("Rename");
            editor.set_h_size_flags(SizeFlags::EXPAND_FILL);
            editor.hide();
            row.add_child(&editor);
            for mut target in [
                button.clone().upcast::<Control>(),
                field.clone().upcast(),
                eye.clone().upcast(),
                row.clone().upcast(),
            ] {
                target.connect(
                    "gui_input",
                    &owner.callable("layer_context").bind(&[index.to_variant()]),
                );
            }
            list.add_child(&row);
            // DragField sets its general-purpose minimum in ready().
            field.set_custom_minimum_size(if small {
                Vector2::new(44., 24.)
            } else {
                Vector2::new(58., 28.)
            });
            field.set_v_size_flags(SizeFlags::SHRINK_CENTER);
        }
    }
}
