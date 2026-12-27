mod blend;
mod blur;
pub(crate) use blend::blend;
use blend::divide_255;
mod brush;
mod tips;
pub(crate) use tips::{TIPS, Tip};
mod curve;
mod effects;
mod smear;
#[cfg(test)]
mod tests;
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    #[inline]
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    #[inline]
    fn add(self, rhs: Self) -> Self {
        Self::new(self.x + rhs.x, self.y + rhs.y)
    }

    #[inline]
    fn sub(self, rhs: Self) -> Self {
        Self::new(self.x - rhs.x, self.y - rhs.y)
    }

    #[inline]
    fn mul(self, value: f32) -> Self {
        Self::new(self.x * value, self.y * value)
    }

    #[inline]
    fn length_squared(self) -> f32 {
        self.x * self.x + self.y * self.y
    }

    #[inline]
    fn distance(self, rhs: Self) -> f32 {
        self.sub(rhs).length_squared().sqrt()
    }

    #[inline]
    fn midpoint(self, rhs: Self) -> Self {
        self.add(rhs).mul(0.5)
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Effect {
    Blur,
    Smear,
}

#[derive(Clone, Copy, Debug)]
pub struct Brush {
    pub effect: Option<Effect>,
    pub diameter: f32,
    pub softness: f32,
    pub color: [u8; 4],
    pub erase: bool,
    pub buildup: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct DirtyRect {
    pub x0: usize,
    pub y0: usize,
    pub x1: usize,
    pub y1: usize,
}

impl DirtyRect {
    pub fn is_empty(&self) -> bool {
        self.x0 >= self.x1 || self.y0 >= self.y1
    }

    pub fn include(&mut self, x: usize, y: usize) {
        if self.is_empty() {
            *self = Self {
                x0: x,
                y0: y,
                x1: x + 1,
                y1: y + 1,
            };
        } else {
            self.x0 = self.x0.min(x);
            self.y0 = self.y0.min(y);
            self.x1 = self.x1.max(x + 1);
            self.y1 = self.y1.max(y + 1);
        }
    }

    #[cfg(test)]
    pub fn area(&self) -> usize {
        if self.is_empty() {
            0
        } else {
            (self.x1 - self.x0) * (self.y1 - self.y0)
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct StrokeStats {
    pub samples: u64,
    pub segments: u64,
    pub tested_pixels: u64,
    pub modified_pixels: u64,
}

pub struct Stroke {
    pub wrap: bool,
    pub pencil: bool,
    pub(crate) tip: Tip,
    pub(crate) ink_min: f32,
    widths: [f32; 2],
    width: usize,
    height: usize,

    points: [Point; 3],
    point_count: usize,
    dab_distance: f64,

    pending_rows: Vec<Option<std::sync::Arc<[u8]>>>,
    pickup: Option<[f32; 4]>,
    scratch: Vec<u8>,
    coverage: Vec<u8>,
    original: Vec<[u8; 4]>,
    touched: Vec<usize>,

    brush: Brush,
    dirty: DirtyRect,
    stats: StrokeStats,
    active: bool,
}

impl Stroke {
    pub fn new(width: usize, height: usize) -> Self {
        let count = width * height;

        Self {
            width,
            height,

            wrap: false,
            pencil: false,
            tip: Tip::Round,
            ink_min: 0.22,
            widths: [1.; 2],
            points: [Point::default(); 3],
            point_count: 0,
            dab_distance: 0.0,

            pending_rows: Vec::new(),
            pickup: None,
            scratch: Vec::new(),
            coverage: vec![0; count],
            original: vec![[0; 4]; count],
            touched: Vec::new(),

            brush: Brush {
                diameter: 24.0,
                softness: 0.25,
                color: [0, 0, 0, 255],
                erase: false,
                buildup: true,
                effect: None,
            },

            dirty: DirtyRect::default(),
            stats: StrokeStats::default(),
            active: false,
        }
    }

    // Keep the document snapshot shared until a brush actually needs the row.
    pub(crate) fn defer_rows(&mut self, rows: &crate::fill_preview::Rows) {
        self.pending_rows.clear();
        self.pending_rows.extend(rows.iter().cloned().map(Some));
    }

    pub(crate) fn load_rows(&mut self, pixels: &mut [u8], start: usize, end: usize) {
        if self.pending_rows.is_empty() || start >= end {
            return;
        }
        let stride = self.width * 4;
        for y in start..end.min(self.height) {
            if let Some(row) = self.pending_rows[y].take() {
                pixels[y * stride..(y + 1) * stride].copy_from_slice(&row);
            }
        }
    }

    pub(crate) fn discard_rows(&mut self) {
        self.pending_rows.clear();
    }

    pub fn begin(&mut self, pixels: &mut [u8], position: Point, brush: Brush) {
        assert_eq!(pixels.len(), self.width * self.height * 4);

        for index in self.touched.drain(..) {
            self.coverage[index] = 0;
        }

        self.brush = Brush {
            diameter: brush.diameter.clamp(1.0, 512.0),
            softness: brush.softness.clamp(0.0, 1.0),
            ..brush
        };

        if self.tip == Tip::Air {
            self.brush.softness = 1.;
        }
        self.widths = [1.; 2];
        if self.tip == Tip::PressureInk {
            self.brush.softness = 0.;
            self.widths = [self.ink_min; 2];
        }
        if self.pencil {
            self.brush.softness = 0.;
            self.brush.color[3] = 255;
        }
        self.points = [position; 3];
        self.point_count = 2;
        self.dab_distance = 0.0;

        self.dirty = DirtyRect::default();
        self.stats = StrokeStats::default();
        self.active = true;
        self.pickup = None;
        if brush.effect.is_some() {
            self.effect_dab(pixels, position);
            return;
        }

        self.rasterize_segment(pixels, position, position, self.widths);
    }

    #[cfg(test)]
    pub fn push(&mut self, pixels: &mut [u8], position: Point) {
        self.push_pressure(pixels, position, 1.);
    }

    pub(crate) fn push_pressure(&mut self, pixels: &mut [u8], position: Point, pressure: f32) {
        if !self.active {
            return;
        }

        let last = self.points[self.point_count - 1];

        if last.distance(position) < 0.05 {
            return;
        }

        self.stats.samples += 1;
        if self.brush.effect.is_some() {
            self.advance_effect(pixels, position, false);
            return;
        }

        let mut width = 1.;
        if self.tip == Tip::PressureInk {
            // Bound width changes by distance so even an abrupt override blends in.
            let travel = last.distance(position);
            let response = 1. - (-travel / (self.brush.diameter * 0.65).max(4.)).exp();
            width = self.widths[1] + (pressure.clamp(self.ink_min, 1.) - self.widths[1]) * response;
        }
        if self.point_count == 2 {
            self.widths[1] = width;
            self.points[2] = position;
            self.point_count = 3;
            return;
        }

        let [p0, p1, p2] = self.points;

        self.rasterize_curve(pixels, p0, p1, p2, position);

        self.widths = [self.widths[1], width];
        self.points = [p1, p2, position];
    }

    pub fn finish(&mut self, pixels: &mut [u8]) {
        if !self.active {
            return;
        }

        if self.brush.effect.is_some() {
            self.advance_effect(pixels, self.points[1], true);
        } else if self.point_count == 3 {
            let [p0, p1, p2] = self.points;

            if self.tip == Tip::PressureInk && self.stats.samples == 1 {
                // A flick may arrive as one motion. Preserve its weight between the two tips.
                let mid = p1.midpoint(p2);
                self.rasterize_segment(pixels, p1, mid, self.widths);
                self.rasterize_segment(pixels, mid, p2, [self.widths[1], self.ink_min]);
            } else {
                if self.tip == Tip::PressureInk {
                    self.widths[1] = self.ink_min;
                }
                self.rasterize_curve(pixels, p0, p1, p2, p2);
            }
            if self.uses_dabs() && self.dab_distance > self.spacing() * 0.5 {
                self.rasterize_segment(pixels, p2, p2, [1.; 2]);
            }
        }

        self.active = false;
        self.point_count = 0;
    }

    pub fn take_dirty(&mut self) -> DirtyRect {
        std::mem::take(&mut self.dirty)
    }

    pub fn stats(&self) -> StrokeStats {
        self.stats
    }
}
