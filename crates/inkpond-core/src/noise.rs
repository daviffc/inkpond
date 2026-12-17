//! Hash-based value noise. No tables, no allocation, identical on every platform.

fn hash(ix: i32, iy: i32, seed: u32) -> u32 {
    let mut h =
        (ix as u32).wrapping_mul(0x8DA6_B343) ^ (iy as u32).wrapping_mul(0xD816_3841) ^ seed.wrapping_mul(0xCB1A_B31F);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5BD1_E995);
    h ^ (h >> 15)
}

fn lattice(ix: i32, iy: i32, seed: u32) -> f32 {
    (hash(ix, iy, seed) & 0x00FF_FFFF) as f32 / 16_777_215.0
}

fn fade(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// Smooth value noise in `[0, 1]`.
pub fn value2(x: f32, y: f32, seed: u32) -> f32 {
    let x0 = x.floor();
    let y0 = y.floor();
    let (ix, iy) = (x0 as i32, y0 as i32);
    let (tx, ty) = (fade(x - x0), fade(y - y0));
    let a = lattice(ix, iy, seed);
    let b = lattice(ix + 1, iy, seed);
    let c = lattice(ix, iy + 1, seed);
    let d = lattice(ix + 1, iy + 1, seed);
    let top = a + (b - a) * tx;
    let bottom = c + (d - c) * tx;
    top + (bottom - top) * ty
}

/// Fractal sum of `octaves` layers of value noise, normalized to `[0, 1]`.
pub fn fbm2(x: f32, y: f32, seed: u32, octaves: u32) -> f32 {
    let (mut sum, mut amp, mut freq, mut norm) = (0.0, 1.0, 1.0, 0.0);
    for o in 0..octaves.max(1) {
        sum += value2(x * freq, y * freq, seed.wrapping_add(o * 1013)) * amp;
        norm += amp;
        amp *= 0.5;
        freq *= 2.0;
    }
    sum / norm
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_and_bounded() {
        for i in 0..2000 {
            let x = i as f32 * 0.37 - 300.0;
            let y = i as f32 * -0.21 + 17.0;
            let v = value2(x, y, 5);
            assert_eq!(v, value2(x, y, 5));
            assert!((0.0..=1.0).contains(&v));
            let f = fbm2(x, y, 5, 4);
            assert!((0.0..=1.0).contains(&f));
        }
    }

    #[test]
    fn continuous() {
        let mut prev = value2(0.0, 0.5, 1);
        for i in 1..1000 {
            let v = value2(i as f32 * 0.001, 0.5, 1);
            assert!((v - prev).abs() < 0.01);
            prev = v;
        }
    }

    #[test]
    fn matches_lattice_at_integers() {
        assert_eq!(value2(3.0, -2.0, 9), lattice(3, -2, 9));
    }

    #[test]
    fn seed_changes_field() {
        let differs = (0..50).any(|i| value2(i as f32 * 1.3, 0.2, 1) != value2(i as f32 * 1.3, 0.2, 2));
        assert!(differs);
    }
}
