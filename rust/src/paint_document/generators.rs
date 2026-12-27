use super::*;
use serde_json::Value;

// Accumulate compact, smooth density kernels before shading. Overlapping
// plumes heat one another instead of drawing hundreds of opaque circles.
struct Plume {
    width: usize,
    step: usize,
    cells: Vec<[f32; 2]>,
    spans: Vec<(usize, usize)>,
}
impl Plume {
    fn new(w: usize, h: usize, work: f32) -> Self {
        let step = ((work.sqrt() / 1100.).ceil() as usize)
            .max(w.min(h).div_ceil(420))
            .max(1);
        let width = w.div_ceil(step) + 1;
        let height = h.div_ceil(step) + 1;
        Self {
            width,
            step,
            cells: vec![[0.; 2]; width * height],
            spans: vec![(width, 0); height],
        }
    }
    fn puff(&mut self, p: Vector2, r: f32, stretch: f32, heat: f32, smoke: f32) {
        let s = self.step as f32;
        let (x, y) = (p.x / s, p.y / s);
        let rx = (r / s).max(0.85);
        let ry = rx * stretch;
        // A tapered flame texture with a bent tip; smoke remains round.
        let tongue = stretch > 1.;
        let bend = if tongue {
            ((p.x * 0.8 + p.y * 0.5) / r.max(0.1)).sin() * 0.65
        } else {
            0.
        };
        let a = (x - rx) as usize;
        let b = self.width.min((x + rx + 1.) as usize);
        if a >= b {
            return;
        }
        for j in (y - ry) as usize..self.spans.len().min((y + ry + 1.) as usize) {
            let span = &mut self.spans[j];
            span.0 = span.0.min(a);
            span.1 = span.1.max(b);
            let height = (j as f32 - y) / ry;
            let v = 1. - height * height;
            let taper = if tongue {
                1. - 0.74 * (-height).max(0.)
            } else {
                1.
            };
            let u = x + rx * bend * (1. - taper);
            let inv = 1. / (rx * taper).max(0.1);
            for (i, c) in self.cells[j * self.width + a..j * self.width + b]
                .iter_mut()
                .enumerate()
            {
                let k = (v - (((i + a) as f32 - u) * inv).powi(2)).max(0.).powi(2);
                c[0] += heat * k;
                c[1] += smoke * k;
            }
        }
    }
    // Advect the density through two scales of rolling eddies. Work on the
    // density grid so the cost stays independent of the number of particles.
    fn curl(&mut self, scale: f32, strength: f32, time: f32, burst: bool) {
        if strength == 0. {
            return;
        }
        let unit = self.step as f32 / scale;
        let amp = strength * if burst { 9. } else { 14. };
        let wave = |a: f32| (a * 0.14).sin() + 0.42 * (a * 0.37).sin() + 0.19 * (a * 0.89).sin();
        let mut offset = Vec::with_capacity(self.width);
        for x in 0..self.width {
            let u = wave(x as f32 * unit + time * 21.);
            let phase = u * 6. + x as f32 * unit * 0.53;
            offset.push((u, (phase * 0.14).sin_cos(), (phase * 0.37).sin_cos()));
        }
        let mut src = Vec::with_capacity(self.width);
        for (j, row) in self.cells.chunks_exact_mut(self.width).enumerate() {
            let (a, b) = self.spans[j];
            if a >= b {
                continue;
            }
            let y = j as f32 * unit + time * if burst { 38. } else { 110. };
            let v = wave(y);
            let shear = amp * if burst { 0.65 } else { 0.38 };
            // A scratch span prevents feeding displaced values back into this frame.
            src.clear();
            src.extend_from_slice(&row[a..b]);
            let (s1, c1) = (y * 0.14).sin_cos();
            let (s2, c2) = (y * 0.37).sin_cos();
            for i in a..b {
                let (u, (a1, b1), (a2, b2)) = offset[i];
                let d =
                    (v + 0.55 * (s1 * b1 + c1 * a1 + 0.42 * (s2 * b2 + c2 * a2))) * shear / unit;
                let x = (i as f32 + d).clamp(a as f32, (b - 1) as f32) - a as f32;
                let k = x as usize;
                let left = src[k];
                let right = src[(k + 1).min(src.len() - 1)];
                let gain = (1. + strength * (0.46 * u + 0.24 * v + 0.35 * u * v)).max(0.08);
                row[i] = [0, 1].map(|c| (left[c] + (right[c] - left[c]) * (x - k as f32)) * gain);
            }
        }
    }
    fn shade(
        &self,
        out: &mut [u8],
        w: usize,
        hot: [f32; 3],
        cool: [f32; 3],
        opacity: f32,
        softness: f32,
    ) {
        let inv = 1. / self.step as f32;
        let palette = std::array::from_fn::<_, 256, _>(|i| {
            let t = i as f32 / 255.;
            [0, 1, 2].map(|j| {
                (cool[j] + (hot[j] - cool[j]) * t + (255. - hot[j]) * (t * 5. - 4.).max(0.) * 0.8)
                    .min(255.)
            })
        });
        // Keep colour math off the full-resolution path. Use extra samples
        // near zero heat to preserve the faint falloff of the glow.
        let shade = |heat: f32, smoke: f32| {
            let flame = (heat * (3.4 - 2.2 * softness)).min(1.);
            let ash = smoke.min(0.88) * (1. - flame);
            let alpha = flame + ash;
            if alpha < 0.002 {
                return [0; 4];
            }
            let rgb = palette[((heat * 330. / (2.6 + heat)) as usize).min(255)];
            let gray = 33. + 70. * (1. - smoke.min(1.));
            let mix = flame / alpha;
            let [r, g, b] = rgb.map(|v| (gray + (v - gray) * mix) as u8);
            [r, g, b, (alpha * opacity * 255. + 0.5) as u8]
        };
        let ramp = std::array::from_fn::<_, 1024, _>(|i| {
            let heat = if i < 256 {
                i as f32 / 256.
            } else {
                1. + (i - 256) as f32 / 64.
            };
            shade(heat, 0.)
        });
        for (y, row) in out.chunks_exact_mut(w * 4).enumerate() {
            let j = y / self.step;
            let (a, b) = self.spans[j];
            let (c, d) = self.spans[j + 1];
            let lo = a.min(c).saturating_sub(1) * self.step;
            let hi = w.min(b.max(d) * self.step);
            if lo >= hi {
                continue;
            }
            let fy = ((y % self.step) as f32 + 0.5) * inv;
            let column = |x: usize| {
                let i = j * self.width + x;
                [0, 1].map(|k| self.cells[i][k] * (1. - fy) + self.cells[i + self.width][k] * fy)
            };
            let mut left = column(lo / self.step);
            for (i, block) in row[4 * lo..4 * hi].chunks_mut(4 * self.step).enumerate() {
                let right = column(lo / self.step + i + 1);
                if left != [0.; 2] || right != [0.; 2] {
                    for (dx, pixel) in block.chunks_exact_mut(4).enumerate() {
                        let t = (dx as f32 + 0.5) * inv;
                        let [heat, smoke] = [0, 1].map(|k| left[k] + (right[k] - left[k]) * t);
                        let rgba = if smoke < 0.002 || heat >= 1. {
                            let index = if heat < 1. {
                                heat * 256.
                            } else {
                                256. + (heat - 1.) * 64.
                            };
                            ramp[((index + 0.5) as usize).min(1023)]
                        } else {
                            shade(heat, smoke)
                        };
                        pixel.copy_from_slice(&rgba);
                    }
                }
                left = right;
            }
        }
    }
}

struct Motion([crate::formula::Formula; 5]);
impl Motion {
    fn compile(v: &Value) -> Option<Self> {
        let read = |key, default| {
            crate::formula::Formula::read(
                v,
                key,
                default,
                &["age", "time", "seed", "phase", "depth", "index"],
            )
        };
        Some(Self([
            read("x", "")?,
            read("y", "")?,
            read("size", "1")?,
            read("opacity", "1")?,
            read("tint", "age")?,
        ]))
    }
}

#[godot_api(secondary)]
impl PaintDocument {
    #[func]
    fn validate_pack_item(kind: GString, source: GString) -> bool {
        let source = source.to_string();
        if source.len() > 8192 {
            return false;
        }
        match kind.to_string().as_str() {
            "brushes" => crate::stroke::Tip::from_pack(&source).is_some(),
            "shaders" => crate::formula::Shader::compile(&source).is_some(),
            "particles" => serde_json::from_str(&source)
                .ok()
                .and_then(|v| Motion::compile(&v))
                .is_some(),
            _ => false,
        }
    }
}

// Each particle has a stable seed and an analytic trajectory. Random seeks,
// playback, baking and a detached export snapshot all sample the same field.
fn particles(spec: &Value, w: usize, h: usize, time: f32, out: &mut [u8]) {
    let get = |name: &str, default: f32, min: f32, max: f32| {
        spec[name]
            .as_f64()
            .map_or(default, |v| (v as f32).clamp(min, max))
    };
    let color = |name: &str| {
        let s = spec[name].as_str().unwrap_or("ffffff");
        let rgb = u32::from_str_radix(s, 16).unwrap_or(0xffffff);
        [16, 8, 0].map(|shift| ((rgb >> shift) & 255) as f32)
    };
    let (from, to) = (color("start_color"), color("end_color"));
    let custom = spec.get("motion").and_then(Motion::compile);
    if spec.get("motion").is_some() && custom.is_none() {
        return;
    }
    let kind = if custom.is_some() {
        4
    } else {
        get("preset", 0., 0., 3.) as usize
    };
    let count = get("amount", 200., 1., 4000.) as usize;
    let mut seed = get("seed", 42., 0., 999999.) as u32;
    let mut random = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) as f32 / 16777216.
    };
    let seconds = time * get("speed", 1., 0., 10.) + get("offset", 0., -60., 60.);
    let life = get("lifetime", 2., 0.05, 60.);

    if seconds < 0. || (kind == 3 && seconds >= life && !spec["repeat"].as_bool().unwrap_or(true)) {
        return;
    }
    let scale = w.min(h) as f32 / 512.;
    let size = get("radius", 2., 0.1, 64.) * scale;
    let wind = get("wind", 0., -1000., 1000.) * scale;
    let gravity = get("gravity", 0., -1000., 1000.) * scale;
    let spread = get("spread", 20., 0., 100.) * 0.01;
    let center = Vector2::new(
        w as f32 * get("x", 50., 0., 100.) * 0.01,
        h as f32 * get("y", 50., 0., 100.) * 0.01,
    );
    let opacity = get("opacity", 100., 0., 100.) * 0.01;
    let softness = get("softness", 50., 0., 100.) * 0.01;
    let trail = get("trail", 0., 0., 120.) * scale;
    let drift = get("drift", 0., 0., 200.) * scale;
    let speed = get("velocity", 200., 0., 1600.) * scale;
    if opacity == 0. {
        return;
    }
    let burst = kind == 3;
    let mut sparks = 0;
    if matches!(kind, 2 | 3) {
        let smoke = get("smoke", if burst { 65. } else { 24. }, 0., 100.) * 0.01;
        let turbulence = get("turbulence", 55., 0., 100.) * 0.01;
        sparks =
            (count as f32 * get("sparks", if burst { 42. } else { 9. }, 0., 100.) * 0.01) as usize;
        let radius = size * if burst { 5. } else { 1. };
        let mut field = Plume::new(w, h, count as f32 * radius * radius);
        let cycle = (seconds / life).fract();
        if burst && cycle < 0.18 {
            let flash = 1. - cycle / 0.18;
            field.puff(
                center,
                radius * (2. + 3. * (1. - flash)),
                1.,
                flash * 5.,
                0.,
            );
        }
        for _ in sparks..count {
            let phase = random();
            let depth = random();
            let age = if burst {
                cycle
            } else {
                (seconds / life + phase).fract()
            };
            let t = age * life;
            let mut p = center + Vector2::new(wind * t, 0.5 * gravity * t * t);
            let (r, heat, ash) = if burst {
                // Clusters of ejecta decelerate into buoyant smoke lobes.
                let angle = (phase * 13.).floor() * 2.39996 + (random() - 0.5) * 0.43;
                let (sy, sx) = angle.sin_cos();
                let travel = speed * life * (1. - (-5. * age).exp()) * (0.012 + 0.30 * depth);
                let swirl = (age * 9. + angle * 3.).sin() * radius * turbulence * age;
                p += Vector2::new(
                    sx * travel - sy * swirl,
                    sy * travel + sx * swirl - speed * t * age * 0.28,
                );
                let cool = (1. - age * (1.7 + depth * 0.9)).max(0.);
                (
                    radius * (0.42 + random() * 0.94) * (0.55 + age * 1.6),
                    cool * cool * 1.65,
                    smoke * age * (1. - age) * 1.65,
                )
            } else {
                // Neighbouring tongues share a moving curl while individual
                // eddies break away and cool as they rise.
                let u = random() - 0.5;
                let curl = (u * 21. + seconds * 5. - age * 9.).sin();
                let lift = 0.38 + 0.42 * depth + 0.2 * (u * 19. + seconds * 3. - age * 5.).cos();
                p.x += u * spread * w as f32 * (1. - 0.68 * age)
                    + drift * age * (curl + 0.6 * (u * 35. + t * 8.).sin());
                p.x += turbulence * radius * (curl + 0.5 * (t * 16. + u * 38.).sin());
                p.y -= speed * t * lift;
                let heat = (1. - age * 1.33).max(0.).powi(2) * (age * 18.).min(1.);
                (
                    radius * (0.5 + random() * 0.8) * (1. - 0.48 * age),
                    heat * 0.78,
                    smoke * age * age * (1. - age) * 2.,
                )
            };
            p.x += drift * age * (phase * std::f32::consts::TAU + t * 4.).sin();
            field.puff(p, r, if burst { 1. } else { 2.25 }, heat, ash);
        }
        field.curl(
            scale,
            turbulence,
            if burst { cycle * life } else { seconds },
            burst,
        );
        // A soft spill behind the hot core lives in layer alpha, so it
        // follows the same transforms, masks and export path as the flames.
        let glow = get("glow", 45., 0., 100.) * 0.01;
        if glow > 0. && sparks < count {
            let power = (count - sparks) as f32 / 300.;
            let t = cycle * life;
            let (origin, r, strength) = if burst {
                (
                    center
                        + Vector2::new(wind * t, 0.5 * gravity * t * t - speed * t * cycle * 0.28),
                    radius * 4. + speed * life * 0.28 * (1. - (-5. * cycle).exp()),
                    (1. - cycle * 1.8).max(0.).powi(2),
                )
            } else {
                let flicker = 0.8 + 0.12 * (seconds * 13.).sin() + 0.08 * (seconds * 23.).sin();
                (
                    center + Vector2::new(wind * life * 0.13, -speed * life * 0.13),
                    radius * 5. + spread * w as f32 * 0.43,
                    flicker,
                )
            };
            if strength > 0. {
                field.puff(origin, r, 1., 0.42 * glow * power.min(1.) * strength, 0.);
            }
        }
        field.shade(out, w, from, to, opacity, softness);
    }
    for i in 0..if matches!(kind, 2 | 3) { sparks } else { count } {
        let depth = 0.45 + 0.55 * random();
        let phase = random();
        let angle = random() * std::f32::consts::TAU;
        let age = if kind == 3 {
            (seconds / life).fract()
        } else {
            (seconds / life + phase).fract()
        };
        let t = age * life;
        let mut r = size * depth;
        let mut alpha = opacity * depth;
        let mut mix = if kind < 2 { depth } else { age * 0.8 };
        let (p, velocity) = if let Some(Motion([x, y, radius, fade, tint])) = &custom {
            let input = [
                age,
                seconds,
                angle / std::f32::consts::TAU,
                phase,
                depth,
                i as f32 / count as f32,
            ];
            let at = |v: &[f32; 6]| {
                center
                    + Vector2::new(x.eval(v).clamp(-8., 8.), y.eval(v).clamp(-8., 8.))
                        * speed
                        * life
                    + Vector2::new(wind * v[0] * life, 0.5 * gravity * (v[0] * life).powi(2))
            };
            let p = at(&input);
            let mut next = input;
            next[0] += 0.001;
            next[1] += 0.001 * life;
            r = size * radius.eval(&input).clamp(0., 8.);
            alpha = opacity * fade.eval(&input).clamp(0., 1.);
            if r == 0. || alpha == 0. {
                continue;
            }
            mix = tint.eval(&input).clamp(0., 1.);
            (p, at(&next) - p)
        } else if kind < 2 {
            let v = Vector2::new(wind, speed * depth + gravity * seconds);
            let x = random() * w as f32 + wind * seconds + drift * (seconds * 2. + angle).sin();
            let y = phase * h as f32 + speed * depth * seconds + 0.5 * gravity * seconds * seconds;
            (
                Vector2::new(x.rem_euclid(w as f32), y.rem_euclid(h as f32)),
                v,
            )
        } else {
            let dir = if burst {
                Vector2::new(angle.cos(), angle.sin())
            } else {
                Vector2::new((random() - 0.5) * spread, -1.)
            };
            let drag = if burst { 1.9 } else { 0.55 };
            let decay = (-drag * age).exp();
            let v = dir * speed * depth * (0.55 + phase);
            let mut pos = center
                + v * (life * (1. - decay) / drag)
                + Vector2::new(
                    wind * t + drift * (angle + t * 5.).sin() * age,
                    0.5 * gravity * t * t,
                );
            if !burst {
                pos.x += (random() - 0.5) * spread * w as f32;
            }
            alpha *= (1. - age * age) * (0.83 + 0.17 * (angle + seconds * 20.).sin());
            r *= if burst { 0.48 } else { 0.13 };
            r *= 1. - age * 0.7;
            (pos, v * decay + Vector2::new(wind, gravity * t))
        };

        let rgb = std::array::from_fn::<_, 3, _>(|i| from[i] + (to[i] - from[i]) * mix);
        let axis = velocity.try_normalized().unwrap_or(Vector2::DOWN);
        let length = trail
            * depth
            * if burst {
                (1. - age) * (age * 9.).min(1.)
            } else {
                1.
            };
        let start = p - axis * length;
        let r = r.clamp(0.55, 128.);
        let lo = Vector2::new(p.x.min(start.x), p.y.min(start.y)) - Vector2::splat(r + 1.);
        let hi = Vector2::new(p.x.max(start.x), p.y.max(start.y)) + Vector2::splat(r + 1.);
        let fade = 0.85 / (length + 0.01);
        let edge = 1. / (1. + softness * r);
        let limit = (r + 0.5).powi(2);
        let x0 = lo.x as usize;
        let x1 = w.min(hi.x as usize);
        if x0 >= x1 {
            continue;
        }
        for y in lo.y as usize..h.min(hi.y as usize) {
            let dy = y as f32 + 0.5 - start.y;
            for x in x0..x1 {
                let dx = x as f32 + 0.5 - start.x;
                let along = (dx * axis.x + dy * axis.y).clamp(0., length);
                let d2 = (dx - axis.x * along).powi(2) + (dy - axis.y * along).powi(2);
                if d2 >= limit {
                    continue;
                }
                let coverage = ((r + 0.5 - d2.sqrt()) * edge).min(1.);
                let a = alpha * coverage * (1. - fade * (length - along));
                let k = (y * w + x) * 4;
                let b = out[k + 3] as f32 / 255. * (1. - a);
                let inv = 1. / (a + b).max(0.00001);
                for j in 0..3 {
                    out[k + j] = ((rgb[j] * a + out[k + j] as f32 * b) * inv).round() as u8;
                }
                out[k + 3] = ((a + b) * 255.).round() as u8;
            }
        }
    }
}
pub(super) fn sample(layer: &mut Layer, time: f32) {
    let Some(json) = layer.options.source.strip_prefix('P') else {
        return;
    };
    let Ok(spec) = serde_json::from_str::<Value>(json) else {
        return;
    };
    let w = layer.pixels[0].len() / 4;
    let mut pixels = vec![0; w * layer.pixels.len() * 4];
    particles(&spec, w, layer.pixels.len(), time, &mut pixels);
    layer.pixels = Arc::new(pixels.chunks_exact(w * 4).map(Arc::from).collect());
}

#[godot_api(secondary)]
impl PaintDocument {
    #[func]
    fn particle_image(&self, source: GString, size: Vector2i, time: f32) -> PackedByteArray {
        if size.x <= 0
            || size.y <= 0
            || size.x > crate::MAX_DIMENSION
            || size.y > crate::MAX_DIMENSION
        {
            return PackedByteArray::new();
        }
        let Ok(spec) = serde_json::from_str::<Value>(&source.to_string()) else {
            return PackedByteArray::new();
        };
        let mut pixels = PackedByteArray::new();
        pixels.resize(size.x as usize * size.y as usize * 4);
        let data = pixels.as_mut_slice();
        data.fill(0);
        particles(&spec, size.x as usize, size.y as usize, time, data);
        pixels
    }
    #[func]
    fn noise_colors(
        &self,
        data: PackedByteArray,
        low: Color,
        high: Color,
        contrast: f32,
        bias: f32,
        levels: i32,
    ) -> PackedByteArray {
        let levels = levels.clamp(2, 256) as f32 - 1.;
        let table: [[_; 4]; 256] = std::array::from_fn(|i| {
            let f = (((i as f32 / 255. - 0.5) * contrast + 0.5 + bias).clamp(0., 1.) * levels)
                .round()
                / levels;
            let c = low.lerp(high, f as f64);
            [c.r, c.g, c.b, c.a].map(|v| (v * 255.).round() as u8)
        });
        let mut result = PackedByteArray::new();
        result.resize(data.len() * 4);
        for (p, &v) in result
            .as_mut_slice()
            .chunks_exact_mut(4)
            .zip(data.as_slice())
        {
            p.copy_from_slice(&table[v as usize]);
        }
        result
    }
}
