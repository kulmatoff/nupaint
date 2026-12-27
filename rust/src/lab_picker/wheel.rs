use super::*;

#[godot_api(secondary)]
impl LabPicker {
    #[func]
    pub(super) fn _on_plane_input(&mut self, event: Gd<InputEvent>) {
        if let Ok(button) = event.clone().try_cast::<InputEventMouseButton>() {
            if button.get_button_index() == MouseButton::LEFT {
                self.plane_dragging = button.is_pressed();

                if self.plane_dragging {
                    self.select_plane_position(button.get_position());
                }

                self.plane().accept_event();
            }

            return;
        }

        if let Ok(motion) = event.try_cast::<InputEventMouseMotion>() {
            if self.plane_dragging {
                self.select_plane_position(motion.get_position());

                self.plane().accept_event();
            }
        }
    }

    #[func]
    pub(super) fn _on_lightness_input(&mut self, event: Gd<InputEvent>) {
        if let Ok(button) = event.clone().try_cast::<InputEventMouseButton>() {
            if button.get_button_index() == MouseButton::LEFT {
                self.strip_dragging = button.is_pressed();

                if self.strip_dragging {
                    self.select_lightness(button.get_position().x);
                }

                self.strip().accept_event();
            }

            return;
        }

        if let Ok(motion) = event.try_cast::<InputEventMouseMotion>() {
            if self.strip_dragging {
                self.select_lightness(motion.get_position().x);

                self.strip().accept_event();
            }
        }
    }

    #[func]
    pub(super) fn _on_marker_resized(&mut self) {
        if self.initialized {
            self.marker().queue_redraw();
        }
    }

    #[func]
    pub(super) fn _draw_marker(&mut self) {
        if !self.initialized {
            return;
        }

        let mut marker = self.marker();

        let size = marker.get_size();

        let position = if self.mode >= 2 {
            let [a, b, _, _] = self.channel_values();
            let (x, y, _) = ranges(self.mode);
            size * Vector2::new(a / x, 1. - b / y)
        } else if self.mode == 0 {
            Vector2::new(
                (self.lab.y - AB_MIN) / (AB_MAX - AB_MIN) * size.x,
                (AB_MAX - self.lab.z) / (AB_MAX - AB_MIN) * size.y,
            )
        } else {
            let angle = self.lch.z.to_radians();
            let radius = self.lch.y / MAX_CHROMA;

            let direction = Vector2::new(angle.cos(), -angle.sin());

            size * 0.5 + Vector2::new(direction.x * size.x, direction.y * size.y) * (radius * 0.5)
        };

        for (color, width) in [(Color::BLACK, 3.0f32), (Color::WHITE, 1.5f32)] {
            marker
                .draw_arc_ex(position, 6.0, 0.0, std::f32::consts::TAU, 32, color)
                .width(width)
                .antialiased(true)
                .done();
        }
    }

    pub(super) fn select_plane_position(&mut self, position: Vector2) {
        let size = self.plane().get_size();

        let u = (position.x / size.x.max(1.0)).clamp(0.0, 1.0);

        let v = (position.y / size.y.max(1.0)).clamp(0.0, 1.0);

        if self.mode >= 2 {
            let (x, y, _) = ranges(self.mode);
            let [_, _, c, k] = self.channel_values();
            self.pick_channels([x * u, y * (1. - v), c, k]);
            return;
        }
        if self.mode == 0 {
            let a = AB_MIN + (AB_MAX - AB_MIN) * u;
            let b = AB_MAX + (AB_MIN - AB_MAX) * v;

            if !LabColor::is_in_gamut(self.lab.x, a, b) {
                return;
            }

            self.lab.y = a;
            self.lab.z = b;

            self.sync_lch_from_lab();
        } else {
            let dx = u * 2.0 - 1.0;
            let dy = 1.0 - v * 2.0;

            let radius = dx.hypot(dy);

            if radius > 1.0 {
                return;
            }

            let chroma = radius * MAX_CHROMA;

            let hue = if chroma < 0.001 {
                self.lch.z
            } else {
                dy.atan2(dx).to_degrees().rem_euclid(360.0)
            };

            if !LabColor::is_lch_in_gamut(self.lch.x, chroma, hue) {
                return;
            }

            self.lch.y = chroma;
            self.lch.z = hue;

            self.sync_lab_from_lch();
        }

        self.strip_dirty = true;

        self.update_selection();
    }

    pub(super) fn select_lightness(&mut self, x: f32) {
        let width = self.strip().get_size().x.max(1.0);

        let lightness = (x / width).clamp(0.0, 1.0) * 100.0;

        if self.mode >= 2 {
            let [a, b, _, k] = self.channel_values();
            self.pick_channels([a, b, lightness * ranges(self.mode).2 / 100., k]);
        } else {
            self._on_l_changed(lightness as f64);
        }
    }

    fn channel_values(&self) -> [f32; 4] {
        ["First", "Second", "Third", "Fourth"]
            .map(|n| self.range(&format!("Channels/{n}")).get_value() as f32)
    }
    fn pick_channels(&mut self, values: [f32; 4]) {
        for (name, v) in ["First", "Second", "Third", "Fourth"]
            .into_iter()
            .zip(values)
        {
            self.range(&format!("Channels/{name}"))
                .set_value_no_signal(v as f64);
        }
        self.updating_controls = true;
        self.set_rgb_color(Color {
            a: self.selected_color.a,
            ..super::channels::to_rgb(self.mode, values)
        });
        self.updating_controls = false;
    }
    pub(super) fn refresh_textures(&mut self) {
        if self.plane_dirty {
            let data = if self.mode >= 2 {
                channel_map(
                    self.mode,
                    self.channel_values(),
                    PLANE_SIZE,
                    PLANE_SIZE,
                    false,
                )
            } else if self.mode == 0 {
                LabColor::generate_ab_plane(self.lab.x, PLANE_SIZE, PLANE_SIZE)
            } else {
                LabColor::generate_lch_wheel(self.lch.x, PLANE_SIZE)
            };

            let target = self.plane();

            Self::update_texture(
                &mut self.plane_texture,
                target,
                PLANE_SIZE,
                PLANE_SIZE,
                data,
            );

            self.plane_dirty = false;
        }

        if self.strip_dirty {
            let data = if self.mode >= 2 {
                channel_map(
                    self.mode,
                    self.channel_values(),
                    STRIP_WIDTH,
                    STRIP_HEIGHT,
                    true,
                )
            } else {
                LabColor::generate_lightness_strip(
                    self.lab.y,
                    self.lab.z,
                    STRIP_WIDTH,
                    STRIP_HEIGHT,
                )
            };

            let target = self.strip();

            Self::update_texture(
                &mut self.strip_texture,
                target,
                STRIP_WIDTH,
                STRIP_HEIGHT,
                data,
            );

            self.strip_dirty = false;
        }
    }

    pub(super) fn update_texture(
        texture: &mut Option<Gd<ImageTexture>>,
        mut target: Gd<TextureRect>,
        width: i32,
        height: i32,
        data: PackedByteArray,
    ) {
        let Some(image) = Image::create_from_data(width, height, false, Format::RGBA8, &data)
        else {
            return;
        };

        if let Some(existing) = texture.as_mut() {
            existing.update(&image);
        } else if let Some(created) = ImageTexture::create_from_image(&image) {
            target.set_texture(&created);

            *texture = Some(created);
        }
    }
}
fn ranges(mode: i32) -> (f32, f32, f32) {
    match mode {
        2 => (255., 255., 255.),
        3 => (100., 100., 100.),
        _ => (360., 100., 100.),
    }
}
fn channel_map(mode: i32, [a, b, c, k]: [f32; 4], w: i32, h: i32, strip: bool) -> PackedByteArray {
    let (mx, my, mz) = ranges(mode);
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let u = x as f32 / (w - 1) as f32;
            let v = 1. - y as f32 / (h - 1) as f32;
            let rgb = super::channels::to_rgb(
                mode,
                if strip {
                    [a, b, mz * u, k]
                } else {
                    [mx * u, my * v, c, k]
                },
            );
            out.extend_from_slice(&[rgb.r, rgb.g, rgb.b, 1.].map(|n| (255. * n).round() as u8));
        }
    }
    out.as_slice().into()
}
