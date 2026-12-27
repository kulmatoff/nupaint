use super::*;

#[godot_api(secondary)]
impl PaintSurface {
    #[func]
    pub fn flood_fill(&mut self, x: i32, y: i32, color: Color, tolerance: f32) {
        self.load_all_rows();
        self.end_stroke();

        if x < 0 || y < 0 || x as usize >= self.width || y as usize >= self.height {
            return;
        }

        let start = y as usize * self.width + x as usize;
        let offset = start * 4;

        let target: [u8; 4] = self.pixels[offset..offset + 4].try_into().unwrap();

        let replacement = [byte(color.r), byte(color.g), byte(color.b), byte(color.a)];

        if target == replacement {
            return;
        }

        let target_lab = pixel_lab(&target);
        let tolerance_sq = tolerance.max(0.0).powi(2);

        let mut visited = vec![false; self.width * self.height];

        let mut queue = VecDeque::new();

        let mut cache: HashMap<u32, bool> = HashMap::new();

        queue.push_back(start);
        visited[start] = true;

        while let Some(index) = queue.pop_front() {
            let offset = index * 4;

            let pixel: [u8; 4] = self.pixels[offset..offset + 4].try_into().unwrap();

            let key = u32::from_le_bytes(pixel);

            let matches = if pixel == target {
                true
            } else if let Some(&cached) = cache.get(&key) {
                cached
            } else {
                let alpha_difference = (pixel[3] as f32 - target[3] as f32).abs() * (100.0 / 255.0);

                let difference_sq = if pixel[3] == 0 && target[3] == 0 {
                    0.0
                } else {
                    let lab = pixel_lab(&pixel);

                    (lab.l - target_lab.l).powi(2)
                        + (lab.a - target_lab.a).powi(2)
                        + (lab.b - target_lab.b).powi(2)
                        + alpha_difference.powi(2)
                };

                let result = difference_sq <= tolerance_sq;

                if cache.len() < 65536 {
                    cache.insert(key, result);
                }

                result
            };

            if !matches {
                continue;
            }

            self.pixels[offset..offset + 4].copy_from_slice(&replacement);

            let px = index % self.width;
            let py = index / self.width;

            let mut neighbors = [usize::MAX; 4];

            if px > 0 {
                neighbors[0] = index - 1;
            }

            if px + 1 < self.width {
                neighbors[1] = index + 1;
            }

            if py > 0 {
                neighbors[2] = index - self.width;
            }

            if py + 1 < self.height {
                neighbors[3] = index + self.width;
            }

            for neighbor in neighbors {
                if neighbor != usize::MAX && !visited[neighbor] {
                    visited[neighbor] = true;
                    queue.push_back(neighbor);
                }
            }
        }
    }
}
