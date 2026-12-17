//! Composes water, koi, lily pads and widgets into a character grid.

use crate::color::Rgb;
use crate::config::{Config, Theme, WidgetConfig};
use crate::grid::{Cell, Grid};
use crate::math::{Vec2, segment_distance, wrap_angle};
use crate::noise;
use crate::pond::{Koi, Pond, SPINE_POINTS, body_radius};
use crate::rng::Rng;
use crate::time::{LocalTime, SysStats};
use crate::widgets;

const BODY_RAMP: &[u8] = b"+*#%@";
const FIN_RAMP: &[u8] = b".:;";
const WATER_RAMP: &[u8] = b".-~";

#[derive(Clone, Debug)]
struct Pad {
    center: Vec2,
    radius: f32,
    notch: f32,
    flower: bool,
}

#[derive(Clone, Debug)]
pub struct Scene {
    theme: Theme,
    pond: Pond,
    pads: Vec<Pad>,
    widgets: Vec<WidgetConfig>,
    cols: usize,
    rows: usize,
    aspect: f32,
    water: Grid,
    water_age: f32,
    water_interval: f32,
    ripples: f32,
    seed: u64,
    pad_count: usize,
    depth: Vec<f32>,
}

impl Scene {
    pub fn new(cfg: &Config, cols: usize, rows: usize, aspect: f32) -> Self {
        let theme = cfg.theme.resolve();
        let aspect = aspect.max(0.1);
        let pond = Pond::new(
            cols as f32,
            rows as f32 * aspect,
            cfg.pond.koi,
            cfg.pond.speed,
            cfg.pond.koi_length,
            theme.koi.len(),
            cfg.seed,
        );
        let mut s = Scene {
            theme,
            pond,
            pads: Vec::new(),
            widgets: cfg.widgets.clone(),
            cols,
            rows,
            aspect,
            water: Grid::new(cols, rows),
            water_age: f32::INFINITY,
            water_interval: cfg.pond.water_interval_ms as f32 / 1000.0,
            ripples: cfg.pond.ripples,
            seed: cfg.seed,
            pad_count: cfg.pond.lily_pads,
            depth: vec![0.0; cols * rows],
        };
        s.place_pads();
        s
    }

    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    pub fn pond(&self) -> &Pond {
        &self.pond
    }

    pub fn dims(&self) -> (usize, usize) {
        (self.cols, self.rows)
    }

    pub fn resize(&mut self, cols: usize, rows: usize) {
        self.cols = cols;
        self.rows = rows;
        self.pond.resize(cols as f32, rows as f32 * self.aspect);
        self.water = Grid::new(cols, rows);
        self.water_age = f32::INFINITY;
        self.depth = vec![0.0; cols * rows];
        self.place_pads();
    }

    fn place_pads(&mut self) {
        let mut rng = Rng::new(self.seed ^ 0x51ED);
        let (w, h) = (self.pond.width(), self.pond.height());
        self.pads = (0..self.pad_count)
            .map(|_| {
                let radius = rng.range(3.0, 7.0) * self.aspect.sqrt();
                Pad {
                    center: Vec2::new(rng.range(0.0, w), rng.range(0.0, h)),
                    radius,
                    notch: rng.range(-std::f32::consts::PI, std::f32::consts::PI),
                    flower: rng.next_f32() < 0.4,
                }
            })
            .collect();
    }

    pub fn update(&mut self, dt: f32) {
        self.pond.step(dt);
        self.water_age += dt.max(0.0);
    }

    fn cell_center(&self, x: usize, y: usize) -> Vec2 {
        Vec2::new(x as f32 + 0.5, (y as f32 + 0.5) * self.aspect)
    }

    fn refresh_water(&mut self) {
        let t = self.pond.time();
        let threshold = 0.72 - 0.25 * self.ripples;
        let seed = self.seed as u32;
        let bg = self.theme.background;
        let water = self.theme.water;
        for y in 0..self.rows {
            for x in 0..self.cols {
                let p = self.cell_center(x, y);
                let n = noise::fbm2(p.x * 0.045 + t * 0.06, p.y * 0.09 - t * 0.02, seed, 3);
                let cell = if self.ripples > 0.0 && n > threshold {
                    let k = ((n - threshold) / (1.0 - threshold)).clamp(0.0, 0.999);
                    let ch = WATER_RAMP[(k * WATER_RAMP.len() as f32) as usize];
                    Cell::new(ch, bg.lerp(water, 0.55 + 0.45 * k))
                } else {
                    Cell::BLANK
                };
                self.water.set(x as i32, y as i32, cell);
            }
        }
        self.water_age = 0.0;
    }

    pub fn compose(&mut self, out: &mut Grid, now: &LocalTime, stats: &SysStats) {
        if out.cols() != self.cols || out.rows() != self.rows {
            *out = Grid::new(self.cols, self.rows);
        }
        if self.water_age >= self.water_interval {
            self.refresh_water();
        }
        out.copy_from(&self.water);
        self.depth.fill(0.0);
        let koi: Vec<Koi> = self.pond.koi().to_vec();
        for k in &koi {
            self.draw_koi(out, k);
        }
        for i in 0..self.pads.len() {
            let pad = self.pads[i].clone();
            self.draw_pad(out, &pad);
        }
        for w in &self.widgets {
            widgets::render(out, w, self.theme.text, now, stats);
        }
    }

    fn draw_koi(&mut self, out: &mut Grid, k: &Koi) {
        let pts = k.body_points();
        let len = k.length;
        let head_dir = {
            let d = pts[0] - pts[1];
            d * (1.0 / d.length().max(1e-5))
        };
        let tail_dir = {
            let d = pts[SPINE_POINTS - 1] - pts[SPINE_POINTS - 2];
            d * (1.0 / d.length().max(1e-5))
        };
        let tail = pts[SPINE_POINTS - 1];
        let tail_tip = tail + tail_dir * (len * 0.2) + tail_dir.perp() * ((k.phase - 5.0).sin() * len * 0.06);
        let fin_root = pts[2];
        let fin_r = body_radius(0.2, len);
        let fins = [
            (
                fin_root + head_dir.perp() * (fin_r * 0.8),
                fin_root + head_dir.perp() * (fin_r * 1.9) - head_dir * (len * 0.08),
            ),
            (
                fin_root - head_dir.perp() * (fin_r * 0.8),
                fin_root - head_dir.perp() * (fin_r * 1.9) - head_dir * (len * 0.08),
            ),
        ];

        let pad = len * 0.3;
        let (mut minx, mut miny, mut maxx, mut maxy) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for p in pts.iter().chain(std::iter::once(&tail_tip)) {
            minx = minx.min(p.x);
            miny = miny.min(p.y);
            maxx = maxx.max(p.x);
            maxy = maxy.max(p.y);
        }
        let x0 = ((minx - pad).floor().max(0.0)) as usize;
        let x1 = ((maxx + pad).ceil().max(0.0) as usize).min(self.cols);
        let y0 = (((miny - pad) / self.aspect).floor().max(0.0)) as usize;
        let y1 = (((maxy + pad) / self.aspect).ceil().max(0.0) as usize).min(self.rows);

        let palette = &self.theme.koi[k.variety % self.theme.koi.len()];
        let bg = self.theme.background;
        for y in y0..y1 {
            for x in x0..x1 {
                let p = self.cell_center(x, y);
                let mut best = 0.0f32;
                let mut best_t = 0.0;
                let mut best_side = 0.0;
                for j in 0..SPINE_POINTS - 1 {
                    let (d, u) = segment_distance(p, pts[j], pts[j + 1]);
                    let t = (j as f32 + u) / (SPINE_POINTS - 1) as f32;
                    let r = body_radius(t, len);
                    if d < r {
                        let dens = 1.0 - d / r;
                        if dens > best {
                            best = dens;
                            best_t = t;
                            let seg = pts[j + 1] - pts[j];
                            best_side = (seg.x * (p.y - pts[j].y) - seg.y * (p.x - pts[j].x)).signum();
                        }
                    }
                }
                let idx = y * self.cols + x;
                let cell = if best > 0.0 {
                    let patch = noise::value2(best_t * 4.0 + (k.seed % 97) as f32, best_side * 1.7, k.seed);
                    let base = palette[((patch * palette.len() as f32) as usize).min(palette.len() - 1)];
                    let ch = BODY_RAMP[((best * BODY_RAMP.len() as f32) as usize).min(BODY_RAMP.len() - 1)];
                    Some((best + 1.0, Cell::new(ch, bg.lerp(base, 0.5 + 0.5 * best))))
                } else {
                    let mut fin = 0.0f32;
                    let (d, _) = segment_distance(p, tail, tail_tip);
                    let r = len * 0.09;
                    if d < r {
                        fin = fin.max(1.0 - d / r);
                    }
                    for (a, b) in fins {
                        let (d, _) = segment_distance(p, a, b);
                        let r = len * 0.06;
                        if d < r {
                            fin = fin.max(1.0 - d / r);
                        }
                    }
                    (fin > 0.0).then(|| {
                        let ch = FIN_RAMP[((fin * FIN_RAMP.len() as f32) as usize).min(FIN_RAMP.len() - 1)];
                        (fin, Cell::new(ch, bg.lerp(palette[0], 0.35 + 0.3 * fin)))
                    })
                };
                if let Some((depth, c)) = cell {
                    if depth > self.depth[idx] {
                        self.depth[idx] = depth;
                        out.set(x as i32, y as i32, c);
                    }
                }
            }
        }
    }

    fn draw_pad(&mut self, out: &mut Grid, pad: &Pad) {
        let r = pad.radius;
        let x0 = (pad.center.x - r).floor().max(0.0) as usize;
        let x1 = ((pad.center.x + r).ceil().max(0.0) as usize).min(self.cols);
        let y0 = ((pad.center.y - r) / self.aspect).floor().max(0.0) as usize;
        let y1 = (((pad.center.y + r) / self.aspect).ceil().max(0.0) as usize).min(self.rows);
        let shade: Rgb = self.theme.pad;
        for y in y0..y1 {
            for x in x0..x1 {
                let d = self.cell_center(x, y) - pad.center;
                let dist = d.length();
                if dist > r {
                    continue;
                }
                if dist > r * 0.25 && wrap_angle(d.angle() - pad.notch).abs() < 0.35 {
                    continue;
                }
                let ch = if dist > r * 0.78 { b'o' } else { b'=' };
                out.set(x as i32, y as i32, Cell::new(ch, self.theme.background.lerp(shade, 0.9 - 0.3 * dist / r)));
            }
        }
        if pad.flower {
            let cx = pad.center.x as i32;
            let cy = (pad.center.y / self.aspect) as i32;
            out.put_str(cx - 1, cy, "*o*", self.theme.flower);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Config, WidgetKind};

    fn now() -> LocalTime {
        LocalTime::from_unix(1_797_513_545, -180)
    }

    fn scene(cfg: &Config) -> Scene {
        Scene::new(cfg, 160, 50, 1.5)
    }

    fn render(s: &mut Scene) -> Grid {
        let mut g = Grid::new(0, 0);
        s.compose(&mut g, &now(), &SysStats::default());
        g
    }

    #[test]
    fn deterministic_frames() {
        let cfg = Config::default();
        let (mut a, mut b) = (scene(&cfg), scene(&cfg));
        for _ in 0..48 {
            a.update(1.0 / 24.0);
            b.update(1.0 / 24.0);
        }
        assert_eq!(render(&mut a), render(&mut b));
    }

    #[test]
    fn koi_are_visible() {
        let mut cfg = Config::default();
        cfg.widgets.clear();
        cfg.pond.lily_pads = 0;
        cfg.pond.ripples = 0.0;
        let mut s = scene(&cfg);
        let g = render(&mut s);
        let body = g.cells().iter().filter(|c| BODY_RAMP.contains(&c.ch)).count();
        assert!(body > 7 * 20, "only {body} body cells");
    }

    #[test]
    fn empty_pond_has_only_water() {
        let mut cfg = Config::default();
        cfg.widgets.clear();
        cfg.pond.koi = 0;
        cfg.pond.lily_pads = 0;
        let mut s = scene(&cfg);
        let g = render(&mut s);
        assert!(g.cells().iter().all(|c| c.is_blank() || WATER_RAMP.contains(&c.ch)));
        assert!(g.cells().iter().any(|c| !c.is_blank()), "ripples expected with default config");
    }

    #[test]
    fn still_water_is_blank() {
        let mut cfg = Config::default();
        cfg.widgets.clear();
        cfg.pond.koi = 0;
        cfg.pond.lily_pads = 0;
        cfg.pond.ripples = 0.0;
        let g = render(&mut scene(&cfg));
        assert!(g.cells().iter().all(|c| c.is_blank()));
    }

    #[test]
    fn water_layer_is_cached_between_refreshes() {
        let mut cfg = Config::default();
        cfg.widgets.clear();
        cfg.pond.koi = 0;
        cfg.pond.lily_pads = 0;
        cfg.pond.water_interval_ms = 1000;
        let mut s = scene(&cfg);
        let first = render(&mut s);
        s.update(0.1);
        assert_eq!(render(&mut s), first);
        for _ in 0..30 {
            s.update(0.1);
        }
        assert_ne!(render(&mut s), first);
    }

    #[test]
    fn widgets_draw_on_top() {
        let mut cfg = Config::default();
        cfg.widgets =
            vec![WidgetConfig { kind: WidgetKind::Text, text: "INKPOND".into(), backdrop: true, ..Default::default() }];
        let g = render(&mut scene(&cfg));
        assert!(g.to_text().lines().next().unwrap().starts_with("INKPOND"));
    }

    #[test]
    fn pads_appear() {
        let mut cfg = Config::default();
        cfg.widgets.clear();
        cfg.pond.koi = 0;
        cfg.pond.ripples = 0.0;
        cfg.pond.lily_pads = 6;
        let g = render(&mut scene(&cfg));
        assert!(g.cells().iter().filter(|c| c.ch == b'=').count() > 20);
    }

    #[test]
    fn resize_keeps_working() {
        let cfg = Config::default();
        let mut s = scene(&cfg);
        s.resize(40, 10);
        s.update(0.5);
        let g = render(&mut s);
        assert_eq!((g.cols(), g.rows()), (40, 10));
        s.resize(0, 0);
        s.update(0.5);
        let g = render(&mut s);
        assert_eq!(g.cells().len(), 0);
    }

    #[test]
    fn consecutive_frames_change_little() {
        let mut cfg = Config::default();
        cfg.widgets.clear();
        let mut s = scene(&cfg);
        let a = render(&mut s);
        s.update(1.0 / 24.0);
        let b = render(&mut s);
        let changed: usize = a.diff_spans(&b).iter().map(|sp| sp.end - sp.start).sum();
        assert!(changed < a.cells().len() / 10, "{changed} of {} cells changed", a.cells().len());
    }
}
