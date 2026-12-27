

#[derive(Debug, Clone, Copy)]
pub struct Lab {
    pub l: f32,
    pub a: f32,
    pub b: f32,
}

impl Lab {
    pub fn new(l: f32, a: f32, b: f32) -> Self {
        Self { l, a, b }
    }
}

const WHITE_X: f32 = 0.95047;
const WHITE_Y: f32 = 1.0;
const WHITE_Z: f32 = 1.08883;

const DELTA: f32 = 6.0 / 29.0;

fn lab_inverse(t: f32) -> f32 {
    if t > DELTA {
        t * t * t
    } else {
        3.0 * DELTA * DELTA * (t - 4.0 / 29.0)
    }
}

fn lab_forward(t: f32) -> f32 {
    if t > DELTA.powi(3) {
        t.cbrt()
    } else {
        t / (3.0 * DELTA * DELTA) + 4.0 / 29.0
    }
}

fn linear_to_srgb(v: f32) -> f32 {
    if v <= 0.0031308 {
        12.92 * v
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

fn srgb_to_linear(v: f32) -> f32 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

pub fn lab_to_linear_rgb(lab: Lab) -> [f32; 3] {
    let fy = (lab.l + 16.0) / 116.0;
    let fx = fy + lab.a / 500.0;
    let fz = fy - lab.b / 200.0;

    let x = WHITE_X * lab_inverse(fx);
    let y = WHITE_Y * lab_inverse(fy);
    let z = WHITE_Z * lab_inverse(fz);

    [
         3.2404542 * x - 1.5371385 * y - 0.4985314 * z,
        -0.9692660 * x + 1.8760108 * y + 0.0415560 * z,
         0.0556434 * x - 0.2040259 * y + 1.0572252 * z,
    ]
}

pub fn lab_to_srgb(lab: Lab) -> [f32; 3] {
    lab_to_linear_rgb(lab)
        .map(|v| linear_to_srgb(v).clamp(0.0, 1.0))
}

pub fn srgb_to_lab(rgb: [f32; 3]) -> Lab {
    let [r, g, b] = rgb.map(srgb_to_linear);

    let x = 0.4124564 * r
          + 0.3575761 * g
          + 0.1804375 * b;

    let y = 0.2126729 * r
          + 0.7151522 * g
          + 0.0721750 * b;

    let z = 0.0193339 * r
          + 0.1191920 * g
          + 0.9503041 * b;

    let fx = lab_forward(x / WHITE_X);
    let fy = lab_forward(y / WHITE_Y);
    let fz = lab_forward(z / WHITE_Z);

    Lab {
        l: 116.0 * fy - 16.0,
        a: 500.0 * (fx - fy),
        b: 200.0 * (fy - fz),
    }
}

pub fn is_in_gamut(lab: Lab) -> bool {
    const EPSILON: f32 = 0.00001;

    lab_to_linear_rgb(lab)
        .iter()
        .all(|&v| {
            v >= -EPSILON && v <= 1.0 + EPSILON
        })
}

pub fn gamut_map(mut lab: Lab) -> Lab {
    lab.l = lab.l.clamp(0.0, 100.0);

    if is_in_gamut(lab) {
        return lab;
    }

    let mut low = 0.0;
    let mut high = 1.0;

    // Reduce chroma while preserving lightness and hue.
    for _ in 0..24 {
        let middle = (low + high) * 0.5;

        let candidate = Lab::new(
            lab.l,
            lab.a * middle,
            lab.b * middle,
        );

        if is_in_gamut(candidate) {
            low = middle;
        } else {
            high = middle;
        }
    }

    Lab::new(
        lab.l,
        lab.a * low,
        lab.b * low,
    )
}

pub fn rgb_to_bytes(rgb: [f32; 3]) -> [u8; 3] {
    rgb.map(|v| {
        (v.clamp(0.0, 1.0) * 255.0).round() as u8
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn black_conversion() {
        let rgb = lab_to_srgb(Lab::new(0.0, 0.0, 0.0));

        assert!(rgb.iter().all(|v| v.abs() < 0.001));
    }

    #[test]
    fn white_conversion() {
        let rgb = lab_to_srgb(Lab::new(100.0, 0.0, 0.0));

        assert!(rgb.iter().all(|v| (v - 1.0).abs() < 0.001));
    }

    #[test]
    fn rgb_round_trip() {
        let original = [0.2, 0.5, 0.8];
        let lab = srgb_to_lab(original);
        let result = lab_to_srgb(lab);

        for i in 0..3 {
            assert!((original[i] - result[i]).abs() < 0.001);
        }
    }

    #[test]
    fn gamut_mapping() {
        let lab = Lab::new(50.0, 127.0, 127.0);
        let mapped = gamut_map(lab);

        assert!(is_in_gamut(mapped));
    }
}
