use godot::classes::RefCounted;
use godot::prelude::*;

use palette::convert::FromColorUnclamped;
use palette::{Lab, Lch, Srgb};

const AB_MIN: f32 = -128.0;
const AB_MAX: f32 = 127.0;
const MAX_CHROMA: f32 = 150.0;
const GAMUT_EPSILON: f32 = 0.00001;

#[derive(GodotClass)]
#[class(base = RefCounted, init)]
pub struct LabColor {
    base: Base<RefCounted>,
}

// Color conversions

fn lab_rgb(l: f32, a: f32, b: f32) -> Srgb<f32> {
    let lab: Lab = Lab::new(l, a, b);
    Srgb::from_color_unclamped(lab)
}

fn lch_rgb(l: f32, c: f32, h: f32) -> Srgb<f32> {
    let lch: Lch = Lch::new(l, c, h);
    Srgb::from_color_unclamped(lch)
}

fn godot_to_rgb(color: Color) -> Srgb<f32> {
    Srgb::new(
        color.r.clamp(0.0, 1.0),
        color.g.clamp(0.0, 1.0),
        color.b.clamp(0.0, 1.0),
    )
}

fn rgb_to_godot(rgb: Srgb<f32>) -> Color {
    Color::from_rgba(
        rgb.red.clamp(0.0, 1.0),
        rgb.green.clamp(0.0, 1.0),
        rgb.blue.clamp(0.0, 1.0),
        1.0,
    )
}

fn channel_valid(v: f32) -> bool {
    v.is_finite() && v >= -GAMUT_EPSILON && v <= 1.0 + GAMUT_EPSILON
}

fn in_gamut(rgb: &Srgb<f32>) -> bool {
    channel_valid(rgb.red) && channel_valid(rgb.green) && channel_valid(rgb.blue)
}

fn to_byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn append_pixel(pixels: &mut Vec<u8>, rgb: &Srgb<f32>, x: usize, y: usize) {
    if in_gamut(rgb) {
        pixels.extend_from_slice(&[to_byte(rgb.red), to_byte(rgb.green), to_byte(rgb.blue), 255]);
    } else {
        append_invalid(pixels, x, y);
    }
}

fn append_invalid(pixels: &mut Vec<u8>, x: usize, y: usize) {
    let shade = if (x / 8 + y / 8) % 2 == 0 { 48 } else { 65 };

    pixels.extend_from_slice(&[shade, shade, shade, 255]);
}

// Reduce chroma while preserving L* and hue.
//
// This is a simple radial gamut-mapping strategy.
fn map_chroma(l: f32, c: f32, h: f32) -> f32 {
    let l = l.clamp(0.0, 100.0);
    let c = c.clamp(0.0, MAX_CHROMA);

    if in_gamut(&lch_rgb(l, c, h)) {
        return c;
    }

    let mut low = 0.0;
    let mut high = c;

    for _ in 0..24 {
        let middle = (low + high) * 0.5;

        if in_gamut(&lch_rgb(l, middle, h)) {
            low = middle;
        } else {
            high = middle;
        }
    }

    low
}

#[godot_api]
impl LabColor {
    // CIELAB

    #[func]
    pub fn lab_to_rgb(l: f32, a: f32, b: f32) -> Color {
        rgb_to_godot(lab_rgb(l, a, b))
    }

    #[func]
    pub fn rgb_to_lab(color: Color) -> Vector3 {
        let lab: Lab = Lab::from_color_unclamped(godot_to_rgb(color));

        Vector3::new(lab.l, lab.a, lab.b)
    }

    #[func]
    pub fn is_in_gamut(l: f32, a: f32, b: f32) -> bool {
        in_gamut(&lab_rgb(l, a, b))
    }

    // CIELCh

    #[func]
    pub fn lch_to_rgb(l: f32, c: f32, h: f32) -> Color {
        rgb_to_godot(lch_rgb(l, c, h))
    }

    #[func]
    pub fn rgb_to_lch(color: Color) -> Vector3 {
        let lch: Lch = Lch::from_color_unclamped(godot_to_rgb(color));

        Vector3::new(lch.l, lch.chroma, lch.hue.into_positive_degrees())
    }

    #[func]
    pub fn lab_to_lch(l: f32, a: f32, b: f32) -> Vector3 {
        let lab: Lab = Lab::new(l, a, b);
        let lch: Lch = Lch::from_color_unclamped(lab);

        Vector3::new(lch.l, lch.chroma, lch.hue.into_positive_degrees())
    }

    #[func]
    pub fn lch_to_lab(l: f32, c: f32, h: f32) -> Vector3 {
        let lch: Lch = Lch::new(l, c, h);
        let lab: Lab = Lab::from_color_unclamped(lch);

        Vector3::new(lab.l, lab.a, lab.b)
    }

    #[func]
    pub fn is_lch_in_gamut(l: f32, c: f32, h: f32) -> bool {
        in_gamut(&lch_rgb(l, c, h))
    }

    #[func]
    pub fn map_lch_to_rgb(l: f32, c: f32, h: f32) -> Color {
        let l = l.clamp(0.0, 100.0);
        let mapped = map_chroma(l, c, h);

        rgb_to_godot(lch_rgb(l, mapped, h))
    }

    #[func]
    pub fn get_max_chroma(l: f32, h: f32) -> f32 {
        map_chroma(l, MAX_CHROMA, h)
    }

    // CIELAB plane

    #[func]
    pub fn generate_ab_plane(l: f32, width: i32, height: i32) -> PackedByteArray {
        let width = width.clamp(2, 1024) as usize;
        let height = height.clamp(2, 1024) as usize;

        let mut pixels = Vec::with_capacity(width * height * 4);

        for y in 0..height {
            let v = y as f32 / (height - 1) as f32;
            let b = AB_MAX - v * (AB_MAX - AB_MIN);

            for x in 0..width {
                let u = x as f32 / (width - 1) as f32;
                let a = AB_MIN + u * (AB_MAX - AB_MIN);

                append_pixel(&mut pixels, &lab_rgb(l, a, b), x, y);
            }
        }

        PackedByteArray::from(pixels.as_slice())
    }

    // CIELCh wheel
    //
    // Right: 0 degrees
    // Top: 90 degrees
    // Left: 180 degrees
    // Bottom: 270 degrees

    #[func]
    pub fn generate_lch_wheel(l: f32, size: i32) -> PackedByteArray {
        let size = size.clamp(2, 1024) as usize;

        let mut pixels = Vec::with_capacity(size * size * 4);

        let center = (size - 1) as f32 * 0.5;

        for y in 0..size {
            for x in 0..size {
                let dx = (x as f32 - center) / center;
                let dy = (center - y as f32) / center;

                let radius = dx.hypot(dy);

                if radius > 1.0 {
                    pixels.extend_from_slice(&[0, 0, 0, 0]);

                    continue;
                }

                let c = radius * MAX_CHROMA;
                let h = dy.atan2(dx).to_degrees();

                append_pixel(&mut pixels, &lch_rgb(l, c, h), x, y);
            }
        }

        PackedByteArray::from(pixels.as_slice())
    }

    // Lightness strip

    #[func]
    pub fn generate_lightness_strip(a: f32, b: f32, width: i32, height: i32) -> PackedByteArray {
        let width = width.clamp(2, 1024) as usize;
        let height = height.clamp(1, 128) as usize;

        let columns: Vec<Srgb<f32>> = (0..width)
            .map(|x| {
                let l = x as f32 / (width - 1) as f32 * 100.0;

                lab_rgb(l, a, b)
            })
            .collect();

        let mut pixels = Vec::with_capacity(width * height * 4);

        for y in 0..height {
            for (x, rgb) in columns.iter().enumerate() {
                append_pixel(&mut pixels, rgb, x, y);
            }
        }

        PackedByteArray::from(pixels.as_slice())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    pub fn lab_lch_round_trip() {
        let original: Lab = Lab::new(60.0, 25.0, -30.0);

        let lch: Lch = Lch::from_color_unclamped(original);

        let result: Lab = Lab::from_color_unclamped(lch);

        assert!((result.l - 60.0).abs() < 0.001);
        assert!((result.a - 25.0).abs() < 0.001);
        assert!((result.b + 30.0).abs() < 0.001);
    }

    #[test]
    pub fn gamut_mapping_reduces_chroma() {
        let l = 60.0;
        let h = 200.0;

        let mapped = map_chroma(l, 150.0, h);

        assert!(mapped < 150.0);
        assert!(in_gamut(&lch_rgb(l, mapped, h)));
    }

    #[test]
    pub fn neutral_gray_is_valid() {
        assert!(in_gamut(&lch_rgb(50.0, 0.0, 0.0)));
    }

    #[test]
    pub fn valid_color_is_preserved() {
        let mapped = map_chroma(50.0, 10.0, 45.0);

        assert!((mapped - 10.0).abs() < 0.001);
    }
}
