use super::*;

impl PaintMain {
    pub(super) fn make_eye_icon(visible: bool) -> Option<Gd<ImageTexture>> {
        const SIZE: usize = 20;

        let mut pixels = vec![0u8; SIZE * SIZE * 4];

        for y in 0..SIZE {
            for x in 0..SIZE {
                let mut coverage = 0.0_f32;

                // Supersampling for smooth icon edges.
                for sy in 0..4 {
                    for sx in 0..4 {
                        let px = x as f32 + (sx as f32 + 0.5) / 4.0 - 10.0;

                        let py = y as f32 + (sy as f32 + 0.5) / 4.0 - 10.0;

                        let shape = (px.abs() / 8.0) + (py / 5.0).powi(2);

                        let outline = (shape - 1.0).abs() < 0.19;

                        let pupil = px * px + py * py < 6.5;

                        let slash = (py - px).abs() < 0.9 && px.abs() < 8.0;

                        let hit = if visible {
                            outline || pupil
                        } else {
                            outline || slash
                        };

                        if hit {
                            coverage += 1.0 / 16.0;
                        }
                    }
                }

                let i = (y * SIZE + x) * 4;

                pixels[i] = 230;
                pixels[i + 1] = 230;
                pixels[i + 2] = 230;

                pixels[i + 3] = (coverage * if visible { 255.0 } else { 150.0 }).round() as u8;
            }
        }

        let image = Image::create_from_data(
            SIZE as i32,
            SIZE as i32,
            false,
            Format::RGBA8,
            &PackedByteArray::from(pixels.as_slice()),
        )?;

        ImageTexture::create_from_image(&image)
    }
}
