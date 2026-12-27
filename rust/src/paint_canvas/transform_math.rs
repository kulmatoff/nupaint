use godot::prelude::*;
#[derive(Clone, Copy)]
pub(super) struct Pose {
    pub center: Vector2,
    pub size: Vector2,
    pub angle: f32,
}
const HANDLES: [(f32, f32); 8] = [
    (-1., -1.),
    (0., -1.),
    (1., -1.),
    (1., 0.),
    (1., 1.),
    (0., 1.),
    (-1., 1.),
    (-1., 0.),
];
impl Pose {
    pub fn handle(self, i: usize) -> Vector2 {
        let (x, y) = HANDLES[i];
        self.center + Vector2::new(x * self.size.x, y * self.size.y).rotated(self.angle) * 0.5
    }
    pub fn local(self, p: Vector2) -> Vector2 {
        (p - self.center).rotated(-self.angle)
    }
    pub fn hit(self, p: Vector2, scale: f32) -> usize {
        if p.distance_to(self.center) * scale < 3. {
            return 8;
        }
        let mut nearest = 8;
        let mut radius = 7. / scale;
        for i in 0..8 {
            let d = p.distance_to(self.handle(i));
            if d < radius {
                nearest = i;
                radius = d;
            }
        }
        if nearest < 8 {
            return nearest;
        }
        let local = self.local(p);
        if local.x.abs() <= self.size.x * 0.5 && local.y.abs() <= self.size.y * 0.5 {
            8
        } else {
            9
        }
    }
}
#[derive(Clone, Copy)]
pub(super) struct Grab {
    pub pose: Pose,
    pub point: Vector2,
    pub handle: usize,
}
impl Grab {
    pub fn update(self, p: Vector2, shift: bool, alt: bool) -> Pose {
        let mut pose = self.pose;
        let delta = p - self.point;
        match self.handle {
            8 => {
                let mut movement = delta.round();
                if shift {
                    if movement.x.abs() > movement.y.abs() {
                        movement.y = 0.
                    } else {
                        movement.x = 0.
                    }
                }
                pose.center += movement;
            }
            9 => {
                pose.angle += (self.point - pose.center).angle_to(p - pose.center);
                if shift {
                    let snap = 15f32.to_radians();
                    pose.angle = (pose.angle / snap).round() * snap;
                }
            }
            i => {
                let (x, y) = HANDLES[i];
                let d = delta.rotated(-pose.angle) * if alt { 2. } else { 1. };
                let mut size = Vector2::new(
                    (pose.size.x + x * d.x).max(1.),
                    (pose.size.y + y * d.y).max(1.),
                );
                if i % 2 == 0 && !shift {
                    let ratio = (size.dot(pose.size) / pose.size.length_squared())
                        .max(1. / pose.size.x.min(pose.size.y));
                    size = pose.size * ratio;
                }
                if !alt {
                    let change = size - pose.size;
                    pose.center +=
                        Vector2::new(change.x * x, change.y * y).rotated(pose.angle) * 0.5;
                }
                pose.size = size;
            }
        }
        pose
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pose() -> Pose {
        Pose {
            center: Vector2::new(30., 15.),
            size: Vector2::new(40., 20.),
            angle: 0.,
        }
    }
    #[test]
    fn resize_keeps_opposite_corner_and_ratio() {
        let original = pose();
        let grab = Grab {
            pose: original,
            point: original.handle(4),
            handle: 4,
        };
        let resized = grab.update(Vector2::new(90., 35.), false, false);
        assert_eq!(resized.handle(0), original.handle(0));
        assert_eq!(resized.size.x / resized.size.y, 2.);
        let centered = grab.update(Vector2::new(90., 35.), true, true);
        assert_eq!(centered.center, original.center);
        assert_eq!(centered.size, Vector2::new(120., 40.));
    }
    #[test]
    fn rotation_snaps_to_fifteen_degrees() {
        let original = pose();
        let grab = Grab {
            pose: original,
            point: original.center + Vector2::RIGHT,
            handle: 9,
        };
        let rotated = grab.update(
            original.center + Vector2::RIGHT.rotated(31f32.to_radians()),
            true,
            false,
        );
        assert!((rotated.angle.to_degrees() - 30.).abs() < 0.001);
    }
}
