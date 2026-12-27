use super::*;

#[derive(PartialEq)]
struct Footprint {
    center: Vector2i,
    dimensions: Vector2i,
    diameter: f32,
    view: Rect2,
    mirrored: bool,
}

pub(super) struct PencilCursor {
    key: Footprint,
    path: PackedVector2Array,
}

impl PaintCanvas {
    pub(super) fn install_zoom_cursor() {
        // Godot has no zoom cursor. Use the otherwise unused HELP slot so
        // native arrows, text cursors and resize handles remain unchanged.
        let mut image = Image::new_gd();
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28">
            <g fill="none" stroke-linecap="round">
              <g stroke="#111" stroke-width="5">
                <path d="M17 17L25 25"/><circle cx="11" cy="11" r="8"/>
              </g>
              <g stroke="white" stroke-width="2">
                <path d="M17 17L25 25"/><circle cx="11" cy="11" r="8"/>
              </g>
            </g>
        </svg>"##;
        if image.load_svg_from_string(svg) == Error::OK {
            if let Some(texture) = ImageTexture::create_from_image(&image) {
                Input::singleton()
                    .set_custom_mouse_cursor_ex(&texture)
                    .shape(godot::classes::input::CursorShape::HELP)
                    .hotspot(Vector2::new(11.0, 11.0))
                    .done();
            }
        }
    }

    pub(super) fn update_mouse_cursor(&mut self, input: &Input) {
        use godot::classes::control::CursorShape;
        let shape = match self.interaction {
            _ if self.transform.is_some() => self.transform_cursor(),
            Interaction::MiddlePan | Interaction::Pan | Interaction::Navigate => CursorShape::MOVE,
            Interaction::Zoom => CursorShape::HELP,
            Interaction::Size | Interaction::Softness => CursorShape::HSIZE,
            Interaction::None
                if input.is_key_pressed(Key::SPACE) || input.is_key_pressed(Key::H) =>
            {
                CursorShape::MOVE
            }
            Interaction::None
                if input.is_key_pressed(Key::Z) && !input.is_key_pressed(Key::CTRL) =>
            {
                CursorShape::HELP
            }
            Interaction::Pick | Interaction::Select => CursorShape::CROSS,
            Interaction::None if matches!(self.tool, RECT..=SIMILAR | QUICK | MAGNETIC) => {
                CursorShape::CROSS
            }
            Interaction::None if self.tool == PICKER || input.is_key_pressed(Key::ALT) => {
                CursorShape::CROSS
            }
            _ => CursorShape::ARROW,
        };
        if self.base().get_default_cursor_shape() != shape {
            self.base_mut().set_default_cursor_shape(shape);
            self.base_mut().queue_redraw();
        }
    }

    pub(super) fn draw_cursor(&mut self, position: Vector2) {
        let factor = self.canvas_rect.size.x / self.width as f32;

        if self.small_pixel_pencil() {
            let center = self.pencil_point(self.image_position(position));
            let key = Footprint {
                center: Vector2i::new(center.x.floor() as i32, center.y.floor() as i32),
                dimensions: Vector2i::new(self.width, self.height),
                diameter: self.brush_size,
                view: self.canvas_rect,
                mirrored: self.mirrored,
            };
            // Motion within one snapped pixel reuses the screen-space path.
            if self
                .pencil_cursor
                .as_ref()
                .is_none_or(|cursor| cursor.key != key)
            {
                let mut points = pencil_outline(
                    key.center.x,
                    key.center.y,
                    key.diameter * 0.5,
                    self.width,
                    self.height,
                );
                for p in &mut points {
                    let screen = self.screen_position(*p);
                    *p = Vector2::new(screen.x.floor() + 0.5, screen.y.floor() + 0.5);
                }
                self.pencil_cursor = Some(PencilCursor {
                    key,
                    path: PackedVector2Array::from(points.as_slice()),
                });
            }
            let path = self.pencil_cursor.as_ref().unwrap().path.clone();
            if !path.is_empty() {
                self.base_mut()
                    .draw_polyline_ex(&path, BLACK)
                    .width(3.)
                    .done();
                self.base_mut()
                    .draw_polyline_ex(&path, WHITE)
                    .width(1.)
                    .done();
            }
            return;
        }
        let radius = (self.brush_size * factor * 0.5).max(1.0);

        let segments = (std::f32::consts::TAU * radius / 2.0)
            .ceil()
            .clamp(48.0, 256.0) as i32;

        if let Some(axis) = self.axis {
            let other = self.screen_position(axis.reflect(self.image_position(position)));
            if self.canvas_rect.contains_point(other) {
                self.draw_ring(other, radius, segments, BLACK, 2.5);
                self.draw_ring(other, radius, segments, Color::from_rgb(0.25, 0.84, 1.), 1.);
            }
        }
        self.draw_ring(position, radius, segments, BLACK, 2.5);

        self.draw_ring(position, radius, segments, WHITE, 1.0);

        if self.brush_softness > 0.01 && !(self.tool == BRUSH && !self.pencil && self.tip.is_ink())
        {
            let inner = radius * (1.0 - self.brush_softness);

            if inner > 1.0 {
                self.draw_ring(
                    position,
                    inner,
                    segments,
                    Color::from_rgba(1.0, 1.0, 1.0, 0.6),
                    1.0,
                );
            }
        }
    }

    pub(super) fn draw_ring(
        &mut self,
        position: Vector2,
        radius: f32,
        segments: i32,
        color: Color,
        width: f32,
    ) {
        self.base_mut()
            .draw_arc_ex(
                position,
                radius,
                0.0,
                std::f32::consts::TAU,
                segments,
                color,
            )
            .width(width)
            .antialiased(true)
            .done();
    }

    pub(super) fn draw_adjustment(&mut self) {
        let origin = self.adjust_origin;

        self.draw_cursor(origin);

        let caption = if matches!(self.interaction, Interaction::Size) {
            format!("Diameter: {} px", self.brush_size.round() as i32)
        } else {
            format!(
                "Softness: {}%",
                (self.brush_softness * 100.0).round() as i32
            )
        };

        let position = origin + Vector2::new(20.0, 35.0);

        let rect = Rect2::new(position, Vector2::new(175.0, 30.0));

        self.base_mut()
            .draw_rect(rect, Color::from_rgba(0.08, 0.08, 0.08, 0.95));

        let font = self.base().get_theme_default_font();

        if let Some(font) = font {
            self.base_mut()
                .draw_string_ex(
                    &font,
                    position + Vector2::new(8.0, 21.0),
                    &GString::from(caption.as_str()),
                )
                .font_size(15)
                .modulate(WHITE)
                .done();
        }
    }

    pub(super) fn draw_lasso(&mut self) {
        if self.lasso.len() < 2 {
            return;
        }

        for axis in [None, self.axis]
            .into_iter()
            .take(1 + usize::from(self.axis.is_some()))
        {
            let mut outline = Vec::with_capacity(self.lasso.len() + 1);

            for &point in &self.lasso {
                outline.push(self.screen_position(axis.map_or(point, |a| a.reflect(point))));
            }

            outline.push(outline[0]);

            let points = PackedVector2Array::from(outline.as_slice());

            self.base_mut()
                .draw_polyline_ex(&points, BLACK)
                .width(3.0)
                .antialiased(true)
                .done();

            self.base_mut()
                .draw_polyline_ex(&points, WHITE)
                .width(1.0)
                .antialiased(true)
                .done();
        }
    }
}

// A disk is one contiguous span per scanline. Trace the two outside
// edges and join them at the caps without drawing any internal seams.
fn pencil_outline(cx: i32, cy: i32, r: f32, w: i32, h: i32) -> Vec<Vector2> {
    let n = r.floor() as i32;
    let mut left = Vec::with_capacity((8 * n + 5) as usize);
    let mut right = Vec::with_capacity((4 * n + 2) as usize);
    for y in (cy - n).max(0)..=(cy + n).min(h - 1) {
        let dx = (r * r - ((y - cy) * (y - cy)) as f32).sqrt().floor() as i32;
        let (lo, hi) = ((cx - dx).max(0), (cx + dx + 1).min(w));
        if lo >= hi {
            continue;
        }
        for (edge, x) in [(&mut left, lo), (&mut right, hi)] {
            let top = Vector2::new(x as f32, y as f32);
            if edge.last() == Some(&top) {
                edge.pop();
            } else {
                edge.push(top);
            }
            edge.push(Vector2::new(x as f32, (y + 1) as f32));
        }
    }
    left.extend(right.into_iter().rev());
    if let Some(&first) = left.first() {
        left.push(first);
    }
    left
}

#[test]
fn snapped_cursor_matches_clipped_disk() {
    for (x, y) in [(0, 0), (16, 15), (29, 6), (-2, 4)] {
        for size in 1..64 {
            let r = size as f32 * 0.5;
            let path = pencil_outline(x, y, r, 30, 32);
            let area = path
                .windows(2)
                .map(|p| p[0].x * p[1].y - p[0].y * p[1].x)
                .sum::<f32>()
                .abs()
                * 0.5;
            let count = (0..960)
                .filter(|i| {
                    let (a, b) = (i % 30 - x, i / 30 - y);
                    (a * a + b * b) as f32 <= r * r
                })
                .count();
            assert_eq!(area, count as f32);
        }
    }
}
