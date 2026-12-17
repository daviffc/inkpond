use std::ops::{Add, AddAssign, Mul, Neg, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub const ZERO: Vec2 = Vec2 { x: 0.0, y: 0.0 };

    pub const fn new(x: f32, y: f32) -> Self {
        Vec2 { x, y }
    }

    pub fn from_angle(a: f32) -> Self {
        Vec2::new(a.cos(), a.sin())
    }

    pub fn dot(self, o: Vec2) -> f32 {
        self.x * o.x + self.y * o.y
    }

    pub fn length(self) -> f32 {
        self.dot(self).sqrt()
    }

    pub fn perp(self) -> Vec2 {
        Vec2::new(-self.y, self.x)
    }

    pub fn angle(self) -> f32 {
        self.y.atan2(self.x)
    }
}

impl Add for Vec2 {
    type Output = Vec2;
    fn add(self, o: Vec2) -> Vec2 {
        Vec2::new(self.x + o.x, self.y + o.y)
    }
}

impl AddAssign for Vec2 {
    fn add_assign(&mut self, o: Vec2) {
        self.x += o.x;
        self.y += o.y;
    }
}

impl Sub for Vec2 {
    type Output = Vec2;
    fn sub(self, o: Vec2) -> Vec2 {
        Vec2::new(self.x - o.x, self.y - o.y)
    }
}

impl Mul<f32> for Vec2 {
    type Output = Vec2;
    fn mul(self, s: f32) -> Vec2 {
        Vec2::new(self.x * s, self.y * s)
    }
}

impl Neg for Vec2 {
    type Output = Vec2;
    fn neg(self) -> Vec2 {
        Vec2::new(-self.x, -self.y)
    }
}

/// Wraps an angle to `(-PI, PI]`.
pub fn wrap_angle(a: f32) -> f32 {
    let tau = std::f32::consts::TAU;
    let mut r = a % tau;
    if r <= -std::f32::consts::PI {
        r += tau;
    } else if r > std::f32::consts::PI {
        r -= tau;
    }
    r
}

/// Distance from `p` to segment `ab`, and the segment parameter of the closest point.
pub fn segment_distance(p: Vec2, a: Vec2, b: Vec2) -> (f32, f32) {
    let ab = b - a;
    let len2 = ab.dot(ab);
    let u = if len2 <= f32::EPSILON { 0.0 } else { ((p - a).dot(ab) / len2).clamp(0.0, 1.0) };
    ((p - (a + ab * u)).length(), u)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    #[test]
    fn vector_ops() {
        let a = Vec2::new(3.0, 4.0);
        assert_eq!(a.length(), 5.0);
        assert_eq!(a + Vec2::new(1.0, 1.0), Vec2::new(4.0, 5.0));
        assert_eq!(a - a, Vec2::ZERO);
        assert_eq!(a * 2.0, Vec2::new(6.0, 8.0));
        assert_eq!(a.perp().dot(a), 0.0);
        assert_eq!(-a, Vec2::new(-3.0, -4.0));
    }

    #[test]
    fn wrap_angle_range() {
        for i in -50..50 {
            let w = wrap_angle(i as f32 * 0.7);
            assert!(w > -PI - 1e-5 && w <= PI + 1e-5, "{w}");
        }
        assert!((wrap_angle(3.0 * PI) - PI).abs() < 1e-4);
    }

    #[test]
    fn segment_distance_cases() {
        let a = Vec2::new(0.0, 0.0);
        let b = Vec2::new(10.0, 0.0);
        let (d, u) = segment_distance(Vec2::new(5.0, 3.0), a, b);
        assert!((d - 3.0).abs() < 1e-6 && (u - 0.5).abs() < 1e-6);
        let (d, u) = segment_distance(Vec2::new(-4.0, 3.0), a, b);
        assert!((d - 5.0).abs() < 1e-6 && u == 0.0);
        let (d, _) = segment_distance(Vec2::new(1.0, 1.0), a, a);
        assert!((d - 2f32.sqrt()).abs() < 1e-6);
    }
}
