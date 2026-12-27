use super::*;
use crate::fill_preview::{Rows, difference, to_lab};

const COLUMNS: i32 = 13;
const LINES: i32 = 9;
const CELL: f32 = 12.;

pub(super) struct Sample {
    pixels: Vec<Option<[u8; 4]>>,
}
impl Sample {
    pub fn capture(rows: &Rows, x: i32, y: i32) -> Self {
        let mut pixels = Vec::with_capacity((COLUMNS * LINES) as usize);
        for j in y - LINES / 2..=y + LINES / 2 {
            for i in x - COLUMNS / 2..=x + COLUMNS / 2 {
                let color = if i >= 0
                    && j >= 0
                    && (j as usize) < rows.len()
                    && (i as usize) < rows[0].len() / 4
                {
                    let offset = i as usize * 4;
                    Some(rows[j as usize][offset..offset + 4].try_into().unwrap())
                } else {
                    None
                };
                pixels.push(color);
            }
        }
        Self { pixels }
    }
    pub fn center(&self) -> [u8; 4] {
        self.pixels[self.pixels.len() / 2].unwrap()
    }
}

pub(super) fn rgba(p: [u8; 4]) -> Color {
    Color::from_rgba8(p[0], p[1], p[2], p[3])
}

fn name(p: [u8; 4]) -> &'static str {
    if p[3] == 0 {
        return "Transparent";
    }
    let target = [p[0], p[1], p[2], 255];
    let lab = to_lab(&target);
    const NAMES: &[(&str, u32)] = &[
        ("Black", 0),
        ("Charcoal", 0x333333),
        ("Gray", 0x808080),
        ("Silver", 0xc0c0c0),
        ("White", 0xffffff),
        ("Red", 0xff0000),
        ("Crimson", 0xdc143c),
        ("Maroon", 0x800000),
        ("Coral", 0xff7f50),
        ("Orange", 0xff8800),
        ("Gold", 0xffd700),
        ("Yellow", 0xffff00),
        ("Cream", 0xfff8dc),
        ("Brown", 0x874521),
        ("Tan", 0xd2b48c),
        ("Olive", 0x808000),
        ("Lime", 0x99ff00),
        ("Green", 0x00ff00),
        ("Forest green", 0x228b22),
        ("Mint", 0x90ffbb),
        ("Teal", 0x008080),
        ("Cyan", 0x00ffff),
        ("Turquoise", 0x40e0d0),
        ("Sky blue", 0x87ceeb),
        ("Blue", 0x0000ff),
        ("Navy", 0x000080),
        ("Indigo", 0x4b0082),
        ("Violet", 0x8f40ff),
        ("Purple", 0x800080),
        ("Lavender", 0xd7c0ff),
        ("Magenta", 0xff00ff),
        ("Pink", 0xffb6c1),
        ("Rose", 0xd34f79),
    ];
    NAMES
        .iter()
        .min_by_key(|(_, v)| {
            let [_, r, g, b] = v.to_be_bytes();
            (difference(&[r, g, b, 255], &target, &lab) * 1000.) as u32
        })
        .unwrap()
        .0
}

impl PaintCanvas {
    pub(super) fn use_loupe(&self) -> bool {
        matches!(self.tool, FILL | SIMILAR)
            && !Input::singleton().is_key_pressed(Key::SPACE)
            && (self.tolerance.is_some() || self.canvas_rect.contains_point(self.mouse_position))
    }
    pub(super) fn loupe_panel(&self) -> Rect2 {
        panel_above(self.base().get_size().y - self.timeline_height())
    }
    pub(super) fn draw_loupe(&mut self) {
        let size = Vector2::new(COLUMNS as f32 * CELL, LINES as f32 * CELL);
        let mut frame = self.loupe_panel();
        if frame.grow(8.).contains_point(self.mouse_position) && self.tolerance.is_none() {
            frame.position.x += size.x + 18.;
        }
        let origin = frame.position + Vector2::new(5., 49.);
        let live;
        let (sample, target) = if let Some(t) = self.tolerance.as_ref() {
            (&t.sample, t.target())
        } else {
            let p = self.image_position(self.mouse_position);
            live = Sample::capture(
                &self.edit_rows(),
                (p.x as i32).clamp(0, self.width - 1),
                (p.y as i32).clamp(0, self.height - 1),
            );
            (&live, live.center())
        };
        let pixels = sample.pixels.clone();
        self.base_mut()
            .draw_rect(frame.grow(1.), Color::from_rgb(0.45, 0.45, 0.45));
        self.base_mut()
            .draw_rect(frame, Color::from_rgb(0.11, 0.11, 0.12));
        let chip = Rect2::new(origin + Vector2::new(1., -39.), Vector2::splat(32.));
        if let Some(checker) = self.checker.clone() {
            self.base_mut().draw_texture_rect(&checker, chip, true);
            self.base_mut()
                .draw_texture_rect(&checker, Rect2::new(origin, size), true);
        }
        self.base_mut().draw_rect(chip, rgba(target));
        if let Some(font) = self.base().get_theme_default_font() {
            let [r, g, b, a] = target;
            let mut hex = format!("#{r:02X}{g:02X}{b:02X}");
            if a != 255 {
                hex.push_str(&format!("{a:02X}"));
            }
            for (text, y) in [(name(target), -27.), (hex.as_str(), -9.)] {
                self.base_mut()
                    .draw_string_ex(&font, origin + Vector2::new(42., y), text)
                    .font_size(13)
                    .modulate(WHITE)
                    .done();
            }
        }
        for (i, pixel) in pixels.into_iter().enumerate() {
            let pos = origin
                + Vector2::new(
                    (if self.mirrored {
                        COLUMNS - 1 - i as i32 % COLUMNS
                    } else {
                        i as i32 % COLUMNS
                    }) as f32,
                    (i as i32 / COLUMNS) as f32,
                ) * CELL;
            let color = pixel.map(rgba).unwrap_or(Color::from_rgb(0.19, 0.19, 0.2));
            self.base_mut()
                .draw_rect(Rect2::new(pos, Vector2::splat(CELL)), color);
        }
        let center = Rect2::new(
            origin + (size - Vector2::splat(CELL)) * 0.5,
            Vector2::splat(CELL),
        );
        self.base_mut()
            .draw_rect_ex(center, BLACK)
            .filled(false)
            .width(3.)
            .done();
        self.base_mut()
            .draw_rect_ex(center, WHITE)
            .filled(false)
            .width(1.)
            .done();
    }
}

// Shift right of the toolbar when the timeline leaves too little space below it.
fn panel_above(bottom: f32) -> Rect2 {
    let size = Vector2::new(COLUMNS as f32 * CELL + 10., LINES as f32 * CELL + 54.);
    let y = bottom - size.y - 9.;
    Rect2::new(Vector2::new(if y < 428. { 90. } else { 9. }, y), size)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn loupe_clears_timeline_and_tools() {
        for bottom in [800. - 36., 800. - 268., 600. - 268.] {
            let panel = panel_above(bottom);
            assert_eq!(panel.end().y, bottom - 9.);
            assert!(panel.position.y >= 428. || panel.position.x >= 88.);
        }
    }
}
