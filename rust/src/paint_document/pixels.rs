use super::*;

#[godot_api(secondary)]
impl PaintDocument {
    pub(crate) fn active_rows(&self) -> Rows {
        self.state.layers[self.state.selected].pixels.clone()
    }

    pub(crate) fn set_active_rows(&mut self, rows: Rows) {
        self.state.layers[self.state.selected].pixels = rows;
    }

    #[func]
    pub fn active_pixels(&self) -> PackedByteArray {
        let mut data = PackedByteArray::new();
        data.resize(self.width * self.height * 4);
        for (dst, row) in data
            .as_mut_slice()
            .chunks_mut(self.width.max(1) * 4)
            .zip(self.state.layers[self.state.selected].pixels.iter())
        {
            dst.copy_from_slice(row);
        }
        data
    }

    #[func]
    pub fn set_layer_pixels(&mut self, data: PackedByteArray) {
        if data.len() == self.width * self.height * 4 {
            self.state.layers[self.state.selected].pixels = Arc::new(
                data.as_slice()
                    .chunks(self.width.max(1) * 4)
                    .map(Arc::from)
                    .collect(),
            );
        }
    }

    #[func]
    pub fn set_layer_region(&mut self, rect: Rect2i, data: PackedByteArray) {
        self.write_region(rect, data, &[]);
    }

    pub(crate) fn write_region(&mut self, rect: Rect2i, data: PackedByteArray, mask: &[u8]) {
        let Some((x0, y0, x1, y1)) = bounds(rect, self.width, self.height) else {
            return;
        };

        let width = x1 - x0;
        let height = y1 - y0;
        let row_bytes = width * 4;

        if data.len() != width * height * 4 {
            return;
        }

        let pixels = Arc::make_mut(&mut self.state.layers[self.state.selected].pixels);

        let source = data.as_slice();

        for row in 0..height {
            let destination_offset = x0 * 4;

            let source_offset = row * row_bytes;

            let src = &source[source_offset..source_offset + row_bytes];
            let start = (y0 + row) * self.width + x0;
            if !mask.is_empty() && !mask[start..start + width].contains(&1) {
                continue;
            }
            let dst = &mut Arc::make_mut(&mut pixels[y0 + row])
                [destination_offset..destination_offset + row_bytes];
            if mask.is_empty() {
                dst.copy_from_slice(src);
            } else {
                for (x, pixel) in dst.chunks_exact_mut(4).enumerate() {
                    if mask[start + x] != 0 {
                        pixel.copy_from_slice(&src[x * 4..x * 4 + 4]);
                    }
                }
            }
        }
    }
}
