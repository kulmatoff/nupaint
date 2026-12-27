use super::*;

#[godot_api(secondary)]
impl PaintSurface {
    #[func]
    pub fn composite(&mut self, source: PackedByteArray, opacity: f32) {
        self.load_all_rows();
        self.end_stroke();

        let source = source.as_slice();

        if source.len() != self.pixels.len() {
            return;
        }

        let opacity = opacity.clamp(0.0, 1.0);

        for (dst, src) in self.pixels.chunks_exact_mut(4).zip(source.chunks_exact(4)) {
            let alpha = src[3] as f32 / 255.0 * opacity;

            if alpha <= 0.0 {
                continue;
            }

            if alpha >= 1.0 {
                dst.copy_from_slice(src);
                continue;
            }

            composite_pixel(
                dst,
                [
                    src[0] as f32 / 255.0,
                    src[1] as f32 / 255.0,
                    src[2] as f32 / 255.0,
                ],
                alpha,
            );
        }
    }
}

#[inline]
pub(crate) fn composite_pixel(destination: &mut [u8], source: [f32; 3], alpha: f32) {
    let sa = alpha.clamp(0.0, 1.0);

    if sa <= 0.0 {
        return;
    }

    if sa >= 1.0 {
        destination[0] = byte(source[0]);
        destination[1] = byte(source[1]);
        destination[2] = byte(source[2]);
        destination[3] = 255;
        return;
    }

    let da = destination[3] as f32 / 255.0;
    let retained = da * (1.0 - sa);
    let out_a = sa + retained;

    if out_a <= 0.000001 {
        destination.fill(0);
        return;
    }

    let inverse = 1.0 / out_a;

    for c in 0..3 {
        let d = destination[c] as f32 / 255.0;

        destination[c] = byte((source[c] * sa + d * retained) * inverse);
    }

    destination[3] = byte(out_a);
}
