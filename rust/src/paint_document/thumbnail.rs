use super::*;

impl PaintDocument {
    pub fn layer_thumbnail(&self, index: i32) -> PackedByteArray {
        const SIZE: usize = 32;

        let Some(layer) = self.state.layers.get(index as usize) else {
            return PackedByteArray::new();
        };

        let mut output = vec![0u8; SIZE * SIZE * 4];

        let scale = (SIZE as f32 / self.width as f32).min(SIZE as f32 / self.height as f32);

        let width = (self.width as f32 * scale).round().max(1.0) as usize;

        let height = (self.height as f32 * scale).round().max(1.0) as usize;

        let ox = (SIZE - width) / 2;
        let oy = (SIZE - height) / 2;

        for y in 0..SIZE {
            for x in 0..SIZE {
                let dst = (y * SIZE + x) * 4;

                let gray = if (x / 4 + y / 4) % 2 == 0 { 220 } else { 165 };

                output[dst..dst + 4].copy_from_slice(&[gray, gray, gray, 255]);

                if x < ox || x >= ox + width || y < oy || y >= oy + height {
                    continue;
                }

                let sx = ((x - ox) * self.width / width).min(self.width - 1);

                let sy = ((y - oy) * self.height / height).min(self.height - 1);

                let src = sx * 4;

                let alpha = layer.pixels[sy][src + 3] as f32 / 255.0;

                for channel in 0..3 {
                    output[dst + channel] = (layer.pixels[sy][src + channel] as f32 * alpha
                        + gray as f32 * (1.0 - alpha))
                        .round() as u8;
                }
            }
        }

        PackedByteArray::from(output.as_slice())
    }
}
