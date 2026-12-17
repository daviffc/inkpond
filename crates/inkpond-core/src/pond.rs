//! Koi simulation. Fish live in an isotropic "world" where one unit is one cell
//! width; the scene maps world y to rows using the cell aspect ratio.

use crate::math::{Vec2, wrap_angle};
use crate::noise;
use crate::rng::Rng;

pub const SPINE_POINTS: usize = 12;
const MAX_TURN: f32 = 1.8;

#[derive(Clone, Debug)]
pub struct Koi {
    pub pos: Vec2,
    pub heading: f32,
    pub speed: f32,
    pub length: f32,
    /// Phase of the swimming undulation.
    pub phase: f32,
    pub variety: usize,
    pub seed: u32,
    wander: f32,
    /// Rope-like body: index 0 is the head, each point trails the previous one.
    spine: [Vec2; SPINE_POINTS],
}

impl Koi {
    fn new(pos: Vec2, heading: f32, length: f32, variety: usize, seed: u32) -> Self {
        let back = -Vec2::from_angle(heading) * Koi::segment_len_for(length);
        let mut spine = [pos; SPINE_POINTS];
        for (i, p) in spine.iter_mut().enumerate() {
            *p = pos + back * i as f32;
        }
        Koi { pos, heading, speed: 0.0, length, phase: 0.0, variety, seed, wander: 0.0, spine }
    }

    fn segment_len_for(length: f32) -> f32 {
        length / (SPINE_POINTS - 1) as f32
    }

    pub fn spine(&self) -> &[Vec2; SPINE_POINTS] {
        &self.spine
    }

    fn follow(&mut self) {
        let seg = Koi::segment_len_for(self.length);
        self.spine[0] = self.pos;
        for i in 1..SPINE_POINTS {
            let d = self.spine[i] - self.spine[i - 1];
            let len = d.length();
            let dir = if len > 1e-5 { d * (1.0 / len) } else { -Vec2::from_angle(self.heading) };
            self.spine[i] = self.spine[i - 1] + dir * seg;
        }
    }

    /// Spine with the swimming wave applied; amplitude grows toward the tail.
    pub fn body_points(&self) -> [Vec2; SPINE_POINTS] {
        let mut out = self.spine;
        let amp = self.length * 0.05;
        for i in 1..SPINE_POINTS {
            let t = i as f32 / (SPINE_POINTS - 1) as f32;
            let d = self.spine[i - 1] - self.spine[i];
            let len = d.length().max(1e-5);
            let perp = (d * (1.0 / len)).perp();
            out[i] = self.spine[i] + perp * ((self.phase - t * 5.0).sin() * amp * t * t);
        }
        out
    }
}

/// Half-width of the body at `t` (0 = head, 1 = tail root), in world units.
pub fn body_radius(t: f32, length: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let shape = if t < 0.25 { 0.55 + 1.8 * t } else { 1.0 - (t - 0.25) / 0.75 * 0.85 };
    length * 0.15 * shape
}

#[derive(Clone, Debug)]
pub struct Pond {
    width: f32,
    height: f32,
    koi: Vec<Koi>,
    rng: Rng,
    time: f32,
    cruise: f32,
    seed: u32,
}

impl Pond {
    pub fn new(width: f32, height: f32, count: usize, cruise: f32, length: f32, varieties: usize, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let width = width.max(1.0);
        let height = height.max(1.0);
        let koi = (0..count)
            .map(|i| {
                let len = length * rng.range(0.75, 1.2);
                let m = len.min(width * 0.25).min(height * 0.25);
                let pos = Vec2::new(rng.range(m, (width - m).max(m)), rng.range(m, (height - m).max(m)));
                Koi::new(
                    pos,
                    rng.range(-std::f32::consts::PI, std::f32::consts::PI),
                    len,
                    i % varieties.max(1),
                    rng.next_u32(),
                )
            })
            .collect();
        Pond { width, height, koi, rng, time: 0.0, cruise, seed: seed as u32 }
    }

    pub fn width(&self) -> f32 {
        self.width
    }

    pub fn height(&self) -> f32 {
        self.height
    }

    pub fn time(&self) -> f32 {
        self.time
    }

    pub fn koi(&self) -> &[Koi] {
        &self.koi
    }

    pub fn resize(&mut self, width: f32, height: f32) {
        self.width = width.max(1.0);
        self.height = height.max(1.0);
        for k in &mut self.koi {
            k.pos.x = k.pos.x.clamp(0.0, self.width);
            k.pos.y = k.pos.y.clamp(0.0, self.height);
            k.follow();
        }
    }

    pub fn step(&mut self, dt: f32) {
        let dt = dt.clamp(0.0, 0.25);
        if dt == 0.0 {
            return;
        }
        self.time += dt;
        let positions: Vec<Vec2> = self.koi.iter().map(|k| k.pos).collect();
        let (w, h) = (self.width, self.height);
        let center = Vec2::new(w * 0.5, h * 0.5);
        for (i, k) in self.koi.iter_mut().enumerate() {
            let mut turn;
            k.wander = (k.wander + self.rng.range(-1.0, 1.0) * dt * 2.0).clamp(-1.0, 1.0);
            turn = k.wander * 0.6;

            let margin = (k.length * 1.2).min(w.min(h) * 0.3);
            let ahead = k.pos + Vec2::from_angle(k.heading) * margin;
            if ahead.x < margin || ahead.x > w - margin || ahead.y < margin || ahead.y > h - margin {
                turn += wrap_angle((center - k.pos).angle() - k.heading) * 2.5;
            }

            let r = k.length * 0.8;
            for (j, other) in positions.iter().enumerate() {
                if i == j {
                    continue;
                }
                let d = k.pos - *other;
                let dist = d.length();
                if dist < r && dist > 1e-3 {
                    turn += wrap_angle(d.angle() - k.heading) * (1.0 - dist / r) * 1.5;
                }
            }

            k.heading = wrap_angle(k.heading + turn.clamp(-MAX_TURN, MAX_TURN) * dt);
            let target = self.cruise * (0.55 + 0.9 * noise::value2(self.time * 0.15, i as f32 * 7.31, self.seed));
            k.speed += (target - k.speed) * (1.0 - (-dt * 1.5).exp());
            k.pos += Vec2::from_angle(k.heading) * (k.speed * dt);
            k.pos.x = k.pos.x.clamp(0.0, w);
            k.pos.y = k.pos.y.clamp(0.0, h);
            k.phase += dt * (1.5 + k.speed / k.length * 6.0);
            k.follow();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pond(count: usize, seed: u64) -> Pond {
        Pond::new(200.0, 100.0, count, 6.0, 20.0, 4, seed)
    }

    #[test]
    fn deterministic_for_same_seed() {
        let mut a = pond(5, 3);
        let mut b = pond(5, 3);
        for _ in 0..500 {
            a.step(1.0 / 24.0);
            b.step(1.0 / 24.0);
        }
        for (x, y) in a.koi().iter().zip(b.koi()) {
            assert_eq!(x.pos, y.pos);
            assert_eq!(x.heading, y.heading);
        }
    }

    #[test]
    fn koi_stay_inside_for_a_long_time() {
        let mut p = pond(8, 11);
        for _ in 0..24 * 600 {
            p.step(1.0 / 24.0);
            for k in p.koi() {
                assert!(k.pos.x >= 0.0 && k.pos.x <= 200.0 && k.pos.y >= 0.0 && k.pos.y <= 100.0);
                assert!(k.pos.x.is_finite() && k.heading.is_finite());
            }
        }
    }

    #[test]
    fn koi_actually_move() {
        let mut p = pond(3, 5);
        let start: Vec<Vec2> = p.koi().iter().map(|k| k.pos).collect();
        for _ in 0..240 {
            p.step(1.0 / 24.0);
        }
        for (k, s) in p.koi().iter().zip(start) {
            assert!((k.pos - s).length() > 5.0);
        }
    }

    #[test]
    fn spine_keeps_segment_length() {
        let mut p = pond(2, 9);
        for _ in 0..300 {
            p.step(1.0 / 24.0);
        }
        for k in p.koi() {
            let seg = k.length / (SPINE_POINTS - 1) as f32;
            for w in k.spine().windows(2) {
                assert!(((w[0] - w[1]).length() - seg).abs() < 1e-3);
            }
            assert_eq!(k.spine()[0], k.pos);
        }
    }

    #[test]
    fn huge_or_zero_dt_is_safe() {
        let mut p = pond(4, 1);
        let before: Vec<Vec2> = p.koi().iter().map(|k| k.pos).collect();
        p.step(0.0);
        p.step(-1.0);
        assert_eq!(before, p.koi().iter().map(|k| k.pos).collect::<Vec<_>>());
        p.step(1000.0);
        assert!((p.time() - 0.25).abs() < 1e-6);
    }

    #[test]
    fn resize_clamps_fish() {
        let mut p = pond(6, 2);
        p.resize(10.0, 5.0);
        for k in p.koi() {
            assert!(k.pos.x <= 10.0 && k.pos.y <= 5.0);
        }
    }

    #[test]
    fn tiny_pond_and_zero_fish() {
        let mut p = Pond::new(0.0, 0.0, 3, 6.0, 20.0, 0, 1);
        p.step(0.1);
        assert_eq!(p.koi().len(), 3);
        let mut empty = pond(0, 1);
        empty.step(0.1);
        assert!(empty.koi().is_empty());
    }

    #[test]
    fn body_profile_is_widest_near_the_front() {
        let l = 20.0;
        assert!(body_radius(0.25, l) > body_radius(0.0, l));
        assert!(body_radius(0.25, l) > body_radius(0.9, l));
        assert!(body_radius(1.0, l) > 0.0);
    }
}
