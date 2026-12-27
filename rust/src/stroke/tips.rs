use super::*;

#[derive(Clone, Default, PartialEq, Eq)]
pub(crate) enum Tip {
    #[default]
    Round,
    Air,
    Pencil,
    PressureInk,
    Custom(std::sync::Arc<[u8]>, u16),
}

pub(crate) const TIPS: &[(Tip, &str)] = &[
    (Tip::Round, "Round"),
    (Tip::Air, "Airbrush"),
    (Tip::Pencil, "Pencil"),
    (Tip::PressureInk, "Pressure Ink"),
];

impl Tip {
    pub(crate) fn is_ink(&self) -> bool {
        *self == Self::PressureInk
    }

    pub(crate) fn preview(&self) -> Vec<u8> {
        let mut stroke = Stroke::new(84, 24);
        stroke.tip = self.clone();
        let mut pixels = vec![0; 84 * 24 * 4];
        let brush = Brush {
            diameter: 11.,
            softness: 0.22,
            color: [231, 235, 247, 255],
            erase: false,
            buildup: true,
            effect: None,
        };
        stroke.begin(&mut pixels, Point::new(7., 16.), brush);
        for (x, y) in [(25., 8.), (55., 16.), (77., 8.)] {
            stroke.push_pressure(
                &mut pixels,
                Point::new(x, y),
                if x == 25. { 1. } else { 0.35 },
            );
        }
        stroke.finish(&mut pixels);
        pixels
    }
}

impl Tip {
    pub(crate) fn from_pack(source: &str) -> Option<Self> {
        let v: serde_json::Value = serde_json::from_str(source).ok()?;
        let spacing = v.get("spacing").map_or(Some(10.), |s| s.as_f64())?;
        if !(1.0..=400.0).contains(&spacing) {
            return None;
        }
        let formula =
            crate::formula::Formula::read(&v, "mask", "", &["x", "y", "radius", "angle"])?;
        let mut pixels = Vec::with_capacity(128 * 128);
        for j in 0..128 {
            for i in 0..128 {
                let x = i as f32 / 63.5 - 1.;
                let y = j as f32 / 63.5 - 1.;
                let amount = formula.eval(&[x, y, x.hypot(y), y.atan2(x)]);
                pixels.push((amount.clamp(0., 1.) * 255.).round() as u8);
            }
        }
        Some(Self::Custom(pixels.into(), spacing.round() as u16))
    }
}
