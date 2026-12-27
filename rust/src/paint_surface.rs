mod composite;
mod flood;
mod polygon;
use godot::classes::RefCounted;
use godot::prelude::*;

use palette::{FromColor, Lab, Srgb};

use std::collections::{HashMap, VecDeque};

use crate::stroke::{Brush, Point, Stroke};

#[derive(GodotClass)]
#[class(base = RefCounted, init)]
pub struct PaintSurface {
    width: usize,
    height: usize,
    pixels: Vec<u8>,
    stroke: Option<Stroke>,
    mirror: Option<Stroke>,
    axis: Option<crate::paint_canvas::guides::Axis>,
    base: Base<RefCounted>,
}

#[inline]
fn byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

#[inline]
fn pixel_lab(pixel: &[u8]) -> Lab {
    Lab::from_color(Srgb::new(
        pixel[0] as f32 / 255.0,
        pixel[1] as f32 / 255.0,
        pixel[2] as f32 / 255.0,
    ))
}

pub(crate) use composite::composite_pixel;

#[godot_api]
impl PaintSurface {
    #[func]
    pub fn initialize(&mut self, width: i32, height: i32) {
        self.width = width.clamp(1, crate::MAX_DIMENSION) as usize;
        self.height = height.clamp(1, crate::MAX_DIMENSION) as usize;

        self.pixels = vec![0; self.width * self.height * 4];

        self.axis = None;
        self.mirror = None;
        self.stroke = Some(Stroke::new(self.width, self.height));
    }

    #[func]
    pub fn get_pixels(&mut self) -> PackedByteArray {
        self.load_all_rows();
        PackedByteArray::from(self.pixels.as_slice())
    }

    pub(crate) fn set_rows(&mut self, rows: &crate::fill_preview::Rows) {
        self.end_stroke();
        if let Some(stroke) = &mut self.stroke {
            stroke.defer_rows(rows);
        }
    }

    fn load_all_rows(&mut self) {
        if let Some(stroke) = &mut self.stroke {
            stroke.load_rows(&mut self.pixels, 0, self.height);
            stroke.discard_rows();
        }
    }

    #[func]
    pub fn set_pixels(&mut self, data: PackedByteArray) {
        self.end_stroke();

        let bytes = data.as_slice();

        if bytes.len() == self.pixels.len() {
            if let Some(stroke) = &mut self.stroke {
                stroke.discard_rows();
            }
            self.pixels.copy_from_slice(bytes);
        }
    }

    #[func]
    pub fn clear(&mut self, color: Color) {
        if let Some(stroke) = &mut self.stroke {
            stroke.discard_rows();
        }
        self.end_stroke();

        let pixel = [byte(color.r), byte(color.g), byte(color.b), byte(color.a)];

        for destination in self.pixels.chunks_exact_mut(4) {
            destination.copy_from_slice(&pixel);
        }
    }

    #[func]
    pub fn begin_stroke(
        &mut self,
        position: Vector2,
        diameter: f32,
        softness: f32,
        color: Color,
        erase: bool,
    ) {
        self.begin_tool_stroke(position, diameter, softness, color, erase, !erase, None);
    }

    pub(crate) fn use_axis(&mut self, axis: Option<crate::paint_canvas::guides::Axis>) {
        self.axis = axis;
        if self.axis.is_some() {
            self.load_all_rows();
            if self.mirror.is_none() {
                self.mirror = Some(Stroke::new(self.width, self.height));
            }
        } else {
            self.mirror = None;
        }
    }
    pub(crate) fn brush_options(
        &mut self,
        wrap: bool,
        pencil: bool,
        tip: crate::stroke::Tip,
        ink_min: f32,
    ) {
        for s in self.stroke.iter_mut().chain(self.mirror.iter_mut()) {
            s.wrap = wrap;
            s.tip = tip.clone();
            s.ink_min = ink_min;
            s.pencil = pencil;
        }
    }
    pub(crate) fn begin_tool_stroke(
        &mut self,
        position: Vector2,
        diameter: f32,
        softness: f32,
        color: Color,
        erase: bool,
        buildup: bool,
        effect: Option<crate::stroke::Effect>,
    ) {
        if let Some(stroke) = self.stroke.as_mut() {
            stroke.finish(&mut self.pixels);

            let brush = Brush {
                diameter,
                softness,
                color: [
                    byte(color.r),
                    byte(color.g),
                    byte(color.b),
                    if erase { 255 } else { byte(color.a) },
                ],
                erase,
                buildup,
                effect,
            };
            stroke.begin(&mut self.pixels, Point::new(position.x, position.y), brush);
            if let (Some(axis), Some(other)) = (self.axis, &mut self.mirror) {
                let p = axis.reflect(position);
                other.begin(&mut self.pixels, Point::new(p.x, p.y), brush);
            }
        }
    }

    #[func]
    pub fn stroke_to(&mut self, position: Vector2) {
        self.stroke_with_pressure(position, 1.);
    }

    pub(crate) fn stroke_with_pressure(&mut self, position: Vector2, pressure: f32) {
        if let Some(stroke) = self.stroke.as_mut() {
            stroke.push_pressure(
                &mut self.pixels,
                Point::new(position.x, position.y),
                pressure,
            );
            if let (Some(axis), Some(other)) = (self.axis, &mut self.mirror) {
                let p = axis.reflect(position);
                other.push_pressure(&mut self.pixels, Point::new(p.x, p.y), pressure);
            }
        }
    }

    #[func]
    pub fn end_stroke(&mut self) {
        if let Some(s) = &mut self.mirror {
            s.finish(&mut self.pixels);
        }
        if let Some(stroke) = self.stroke.as_mut() {
            stroke.finish(&mut self.pixels);
        }
    }

    #[func]
    pub fn take_dirty_rect(&mut self) -> Rect2i {
        let Some(stroke) = self.stroke.as_mut() else {
            return Rect2i::default();
        };

        let mut dirty = stroke.take_dirty();
        if let Some(s) = &mut self.mirror {
            let b = s.take_dirty();
            if !b.is_empty() {
                dirty.include(b.x0, b.y0);
                dirty.include(b.x1 - 1, b.y1 - 1);
            }
        }

        if dirty.is_empty() {
            return Rect2i::default();
        }

        Rect2i::new(
            Vector2i::new(dirty.x0 as i32, dirty.y0 as i32),
            Vector2i::new((dirty.x1 - dirty.x0) as i32, (dirty.y1 - dirty.y0) as i32),
        )
    }

    #[func]
    pub fn get_region(&mut self, rect: Rect2i) -> PackedByteArray {
        let x0 = rect.position.x.clamp(0, self.width as i32) as usize;

        let y0 = rect.position.y.clamp(0, self.height as i32) as usize;

        let x1 = rect
            .position
            .x
            .saturating_add(rect.size.x)
            .clamp(0, self.width as i32) as usize;

        let y1 = rect
            .position
            .y
            .saturating_add(rect.size.y)
            .clamp(0, self.height as i32) as usize;

        if x0 >= x1 || y0 >= y1 {
            return PackedByteArray::new();
        }

        if let Some(stroke) = &mut self.stroke {
            stroke.load_rows(&mut self.pixels, y0, y1);
        }
        let mut output = Vec::with_capacity((x1 - x0) * (y1 - y0) * 4);

        for y in y0..y1 {
            let start = (y * self.width + x0) * 4;
            let end = (y * self.width + x1) * 4;

            output.extend_from_slice(&self.pixels[start..end]);
        }

        PackedByteArray::from(output.as_slice())
    }

    #[func]
    pub fn stroke_statistics(&self) -> GString {
        let Some(stroke) = self.stroke.as_ref() else {
            return GString::from("No stroke");
        };

        let stats = stroke.stats();

        let result = format!(
            "Samples: {} | Segments: {} | Tested: {} | Modified: {}",
            stats.samples, stats.segments, stats.tested_pixels, stats.modified_pixels,
        );

        GString::from(result.as_str())
    }
}
