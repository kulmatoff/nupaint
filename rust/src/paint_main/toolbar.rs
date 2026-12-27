use super::*;

#[godot_api(secondary)]
impl PaintMain {
    #[func]
    pub(super) fn select_tool(&mut self, index: i32) {
        if index == 33 {
            let mut canvas = self.canvas();
            if canvas.bind().has_selection() {
                canvas.bind_mut().transfer_selected_pixels(false);
            } else {
                self.duplicate_layer();
            }
            return;
        }
        if index == 34 {
            let mut canvas = self.canvas();
            if canvas.bind().has_selection() || canvas.bind().mask_paint {
                canvas.bind_mut().clear_layer();
            }
            return;
        }
        if (30..=32).contains(&index) {
            self.canvas().bind_mut().selection_command(index);
            return;
        }
        if !crate::tools::valid(index) {
            return;
        }

        {
            let mut canvas = self.canvas();
            let mut state = canvas.bind_mut();

            state.finish_interaction();
            state.selection.path.clear();
            state.set_tool(index);
            drop(state);
            canvas.queue_redraw();
        }

        if self.base().has_meta("placement_cancel") {
            self.base()
                .get_meta("placement_cancel")
                .to::<Callable>()
                .call(&[]);
        }
        self.highlight_tool(index);
    }
    #[func]
    fn highlight_tool(&mut self, index: i32) {
        let tint = |active: bool| {
            if active {
                Color::from_rgb(0.45, 0.87, 1.)
            } else {
                Color::WHITE
            }
        };
        for (name, first, tools) in [
            ("%SelectMenu", RECT, SELECT_NAMES.as_slice()),
            ("%WarpMenu", PUSH, WARP_NAMES.as_slice()),
        ] {
            let mut menu = self.base().get_node_as::<MenuButton>(name);
            let active = (first..first + tools.len() as i32).contains(&index);
            let title = match (first, index) {
                (RECT, RECT) => "Rect ▾",
                (RECT, ELLIPSE) => "Oval ▾",
                (RECT, QUICK) => "Quick ▾",
                (RECT, MAGNETIC) => "Edge ▾",
                (RECT, FREE) => "Free ▾",
                (RECT, POLYGON) => "Poly ▾",
                (RECT, WAND) => "Wand ▾",
                (RECT, SIMILAR) => "Color ▾",
                (RECT, PAINT_MASK) => "Mask ▾",
                (RECT, _) => "Select ▾",
                (_, PUSH) => "Push ▾",
                (_, EXPAND) => "Grow ▾",
                (_, PINCH) => "Pinch ▾",
                (_, CW) => "CW ▾",
                (_, CCW) => "CCW ▾",
                _ => "Warp ▾",
            };
            menu.set_text(title);
            if first == RECT {
                let hint = match index {
                    POLYGON => {
                        "Click corners, then double-click or press Enter to close. Esc cancels."
                    }
                    WAND => "Click a connected region, then adjust Tolerance.",
                    SIMILAR => "Click to match colors across the layer, then adjust Tolerance.",
                    QUICK => "Drag across regions, then release to adjust Tolerance.",
                    MAGNETIC => "Drag near an edge to snap the lasso to it.",
                    PAINT_MASK => "Paint a selection. Use [ and ] to resize.",
                    _ => "Select a region on the canvas.",
                };
                menu.set_tooltip_text(
                    format!("{hint}\nShift adds · Alt subtracts · Shift+Alt intersects").as_str(),
                );
            }
            menu.set_modulate(tint(active));
            if let Some(mut popup) = menu.get_popup() {
                for i in 0..tools.len() as i32 {
                    popup.set_item_checked(i, first + i == index);
                }
            }
        }
        for &(i, name, _, _) in crate::tools::BUTTONS {
            let mut button = self.base().get_node_as::<Button>(name);
            if i == crate::tools::FILL {
                let gradient = index == crate::tools::GRADIENT;
                button.set_text(if gradient { "Grad ▾" } else { "Fill ▾" });
                button.set_modulate(tint(gradient || i == index));
                continue;
            }
            button.set_pressed_no_signal(i == index);
            button.set_modulate(tint(i == index));
        }
    }
}

impl PaintMain {
    pub(super) fn setup_tools(&mut self) {
        let owner = self.to_gd();
        for (name, first, tools) in [
            ("%SelectMenu", RECT, SELECT_NAMES.as_slice()),
            ("%WarpMenu", PUSH, WARP_NAMES.as_slice()),
        ] {
            let menu = self.base().get_node_as::<MenuButton>(name);
            if let Some(mut popup) = menu.get_popup() {
                for (i, text) in tools.iter().enumerate() {
                    popup
                        .add_radio_check_item_ex(*text)
                        .id(first + i as i32)
                        .done();
                }
                popup.connect("id_pressed", &owner.callable("select_tool"));
            }
        }

        for &(index, name, _, _) in crate::tools::BUTTONS {
            let mut button = self.base().get_node_as::<Button>(name);

            if index == crate::tools::FILL {
                continue;
            }
            button.connect(
                "pressed",
                &owner.callable("select_tool").bind(&[index.to_variant()]),
            );
        }
    }
}
