//! Ties the scene, the rasterizer and the framebuffer together. The platform
//! layer calls `frame` on a timer and blits the returned rectangles.

use crate::config::Config;
use crate::grid::Grid;
use crate::raster::{Framebuffer, Rasterizer, Rect};
use crate::scene::Scene;
use crate::time::{LocalTime, SysStats};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Damage {
    None,
    Full,
    Rects(Vec<Rect>),
}

pub struct Engine {
    config: Config,
    raster: Rasterizer,
    scene: Scene,
    fb: Framebuffer,
    prev: Grid,
    next: Grid,
    needs_full: bool,
}

impl Engine {
    pub fn new(config: Config, width: u32, height: u32) -> Self {
        let theme = config.theme.resolve();
        let raster = Rasterizer::new(config.render.scale, config.render.line_gap, theme.background);
        let (cols, rows) = raster.grid_dims(width, height);
        Engine {
            scene: Scene::new(&config, cols, rows, raster.aspect()),
            fb: Framebuffer::new(width, height, theme.background),
            prev: Grid::new(cols, rows),
            next: Grid::new(cols, rows),
            raster,
            config,
            needs_full: true,
        }
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    pub fn framebuffer(&self) -> &Framebuffer {
        &self.fb
    }

    pub fn grid(&self) -> &Grid {
        &self.prev
    }

    pub fn scene(&self) -> &Scene {
        &self.scene
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == self.fb.width() && height == self.fb.height() {
            return;
        }
        *self = Engine::new(self.config.clone(), width, height);
    }

    pub fn reconfigure(&mut self, config: Config) {
        let (w, h) = (self.fb.width(), self.fb.height());
        *self = Engine::new(config, w, h);
    }

    pub fn invalidate(&mut self) {
        self.needs_full = true;
    }

    pub fn frame(&mut self, dt: f32, now: &LocalTime, stats: &SysStats) -> Damage {
        self.scene.update(dt);
        self.scene.compose(&mut self.next, now, stats);
        let damage = if self.needs_full {
            self.raster.draw_full(&mut self.fb, &self.next);
            self.needs_full = false;
            Damage::Full
        } else {
            let rects = self.raster.draw_diff(&mut self.fb, &self.prev, &self.next);
            if rects.is_empty() { Damage::None } else { Damage::Rects(rects) }
        };
        std::mem::swap(&mut self.prev, &mut self.next);
        damage
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now() -> LocalTime {
        LocalTime::from_unix(1_797_513_545, -180)
    }

    #[test]
    fn first_frame_is_full_then_incremental() {
        let mut e = Engine::new(Config::default(), 640, 360);
        assert_eq!(e.frame(0.04, &now(), &SysStats::default()), Damage::Full);
        match e.frame(0.04, &now(), &SysStats::default()) {
            Damage::Rects(r) => assert!(!r.is_empty()),
            other => panic!("expected rects, got {other:?}"),
        }
    }

    #[test]
    fn incremental_framebuffer_matches_full_redraw() {
        let mut e = Engine::new(Config::default(), 800, 480);
        for _ in 0..120 {
            e.frame(1.0 / 24.0, &now(), &SysStats::default());
        }
        let theme = e.config().theme.resolve();
        let r = Rasterizer::new(e.config().render.scale, e.config().render.line_gap, theme.background);
        let mut full = Framebuffer::new(800, 480, theme.background);
        r.draw_full(&mut full, e.grid());
        assert_eq!(&full, e.framebuffer());
    }

    #[test]
    fn invalidate_forces_full() {
        let mut e = Engine::new(Config::default(), 320, 200);
        e.frame(0.0, &now(), &SysStats::default());
        e.invalidate();
        assert_eq!(e.frame(0.0, &now(), &SysStats::default()), Damage::Full);
    }

    #[test]
    fn static_scene_reports_no_damage() {
        let mut cfg = Config::default();
        cfg.pond.koi = 0;
        let mut e = Engine::new(cfg, 320, 200);
        e.frame(0.0, &now(), &SysStats::default());
        assert_eq!(e.frame(0.0, &now(), &SysStats::default()), Damage::None);
    }

    #[test]
    fn resize_and_reconfigure() {
        let mut e = Engine::new(Config::default(), 320, 200);
        e.resize(640, 400);
        assert_eq!(e.framebuffer().width(), 640);
        let mut cfg = Config::default();
        cfg.render.scale = 2;
        e.reconfigure(cfg);
        assert_eq!(e.frame(0.0, &now(), &SysStats::default()), Damage::Full);
        assert_eq!(e.grid().cols(), 640 / 16);
    }
}
