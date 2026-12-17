//! Desktop widgets drawn straight into the wallpaper grid: no extra windows, no extra cost.

use crate::color::Rgb;
use crate::config::{Anchor, WidgetConfig, WidgetKind};
use crate::grid::{Cell, Grid};
use crate::raster::glyph;
use crate::time::{LocalTime, SysStats};

pub fn content(cfg: &WidgetConfig, now: &LocalTime, stats: &SysStats) -> String {
    match cfg.kind {
        WidgetKind::Clock => now.clock_text(cfg.seconds, cfg.hour12),
        WidgetKind::Date => now.date_text(),
        WidgetKind::Text => cfg.text.clone(),
        WidgetKind::Stats => {
            let pct = |v: Option<f32>| v.map_or_else(|| " --".to_string(), |p| format!("{:>3.0}", p.clamp(0.0, 100.0)));
            format!("CPU {}%  RAM {}%", pct(stats.cpu_percent), pct(stats.mem_percent))
        }
    }
}

/// Size in cells of `text` drawn normally or with the big font.
pub fn measure(text: &str, big: bool) -> (i32, i32) {
    let n = text.chars().count() as i32;
    if big { (n * 8, 8) } else { (n, 1) }
}

/// Top-left cell for a box of `w`x`h` anchored inside a `cols`x`rows` grid.
pub fn place(anchor: Anchor, offset: [i32; 2], w: i32, h: i32, cols: i32, rows: i32) -> (i32, i32) {
    let (left, mid_x, right) = (0, (cols - w) / 2, cols - w);
    let (top, mid_y, bottom) = (0, (rows - h) / 2, rows - h);
    let (x, y) = match anchor {
        Anchor::TopLeft => (left, top),
        Anchor::Top => (mid_x, top),
        Anchor::TopRight => (right, top),
        Anchor::Left => (left, mid_y),
        Anchor::Center => (mid_x, mid_y),
        Anchor::Right => (right, mid_y),
        Anchor::BottomLeft => (left, bottom),
        Anchor::Bottom => (mid_x, bottom),
        Anchor::BottomRight => (right, bottom),
    };
    (x + offset[0], y + offset[1])
}

pub fn draw_big(grid: &mut Grid, x: i32, y: i32, text: &str, fill: u8, color: Rgb) {
    for (i, c) in text.chars().enumerate() {
        let bits = glyph(if c.is_ascii() { c as u8 } else { b'?' });
        for (gy, row) in bits.iter().enumerate() {
            for gx in 0..8 {
                if row >> gx & 1 == 1 {
                    grid.set(x + i as i32 * 8 + gx, y + gy as i32, Cell::new(fill, color));
                }
            }
        }
    }
}

pub fn render(grid: &mut Grid, cfg: &WidgetConfig, default_color: Rgb, now: &LocalTime, stats: &SysStats) {
    let text = content(cfg, now, stats);
    let big = cfg.big && cfg.kind != WidgetKind::Stats;
    let (w, h) = measure(&text, big);
    let (x, y) = place(cfg.anchor, cfg.offset, w, h, grid.cols() as i32, grid.rows() as i32);
    if cfg.backdrop {
        for yy in y - 1..y + h + 1 {
            for xx in x - 1..x + w + 1 {
                grid.set(xx, yy, Cell::BLANK);
            }
        }
    }
    let color = cfg.color.unwrap_or(default_color);
    if big {
        draw_big(grid, x, y, &text, cfg.fill as u8, color);
    } else {
        grid.put_str(x, y, &text, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noon() -> LocalTime {
        LocalTime { year: 2026, month: 12, day: 17, weekday: 4, hour: 21, minute: 5, second: 9 }
    }

    #[test]
    fn content_per_kind() {
        let s = SysStats { cpu_percent: Some(3.4), mem_percent: None };
        let mk = |kind| WidgetConfig { kind, text: "hi".into(), ..Default::default() };
        assert_eq!(content(&mk(WidgetKind::Clock), &noon(), &s), "21:05");
        assert_eq!(content(&mk(WidgetKind::Date), &noon(), &s), "THURSDAY  17 DECEMBER 2026");
        assert_eq!(content(&mk(WidgetKind::Text), &noon(), &s), "hi");
        assert_eq!(content(&mk(WidgetKind::Stats), &noon(), &s), "CPU   3%  RAM  --%");
    }

    #[test]
    fn placement_for_every_anchor() {
        let (w, h, c, r) = (4, 2, 20, 10);
        assert_eq!(place(Anchor::TopLeft, [0, 0], w, h, c, r), (0, 0));
        assert_eq!(place(Anchor::Top, [0, 0], w, h, c, r), (8, 0));
        assert_eq!(place(Anchor::TopRight, [-1, 1], w, h, c, r), (15, 1));
        assert_eq!(place(Anchor::Left, [0, 0], w, h, c, r), (0, 4));
        assert_eq!(place(Anchor::Center, [0, 0], w, h, c, r), (8, 4));
        assert_eq!(place(Anchor::Right, [0, 0], w, h, c, r), (16, 4));
        assert_eq!(place(Anchor::BottomLeft, [0, 0], w, h, c, r), (0, 8));
        assert_eq!(place(Anchor::Bottom, [0, 0], w, h, c, r), (8, 8));
        assert_eq!(place(Anchor::BottomRight, [0, 0], w, h, c, r), (16, 8));
    }

    #[test]
    fn small_text_widget_draws_text() {
        let mut g = Grid::new(10, 2);
        let cfg = WidgetConfig {
            kind: WidgetKind::Text,
            text: "koi".into(),
            anchor: Anchor::BottomRight,
            ..Default::default()
        };
        render(&mut g, &cfg, Rgb::new(9, 9, 9), &noon(), &SysStats::default());
        assert_eq!(g.to_text(), "          \n       koi\n");
        assert_eq!(g.get(7, 1).unwrap().fg, Rgb::new(9, 9, 9));
    }

    #[test]
    fn big_clock_uses_fill_and_font_bits() {
        let mut g = Grid::new(40, 8);
        let cfg = WidgetConfig { kind: WidgetKind::Clock, big: true, fill: '@', ..Default::default() };
        render(&mut g, &cfg, Rgb::new(1, 1, 1), &noon(), &SysStats::default());
        let lit = g.cells().iter().filter(|c| c.ch == b'@').count();
        let expected: u32 = "21:05".bytes().map(|b| glyph(b).iter().map(|r| r.count_ones()).sum::<u32>()).sum();
        assert_eq!(lit as u32, expected);
        assert!(g.cells().iter().all(|c| c.is_blank() || c.ch == b'@'));
    }

    #[test]
    fn backdrop_clears_around_widget() {
        let mut g = Grid::new(10, 3);
        for y in 0..3 {
            g.put_str(0, y, "xxxxxxxxxx", Rgb::new(0, 0, 0));
        }
        let cfg = WidgetConfig {
            kind: WidgetKind::Text,
            text: "ab".into(),
            anchor: Anchor::Center,
            backdrop: true,
            ..Default::default()
        };
        render(&mut g, &cfg, Rgb::new(5, 5, 5), &noon(), &SysStats::default());
        assert_eq!(g.to_text(), "xxx    xxx\nxxx ab xxx\nxxx    xxx\n");
    }

    #[test]
    fn widgets_off_screen_do_not_panic() {
        let mut g = Grid::new(3, 1);
        let cfg = WidgetConfig {
            kind: WidgetKind::Clock,
            big: true,
            offset: [-500, 900],
            backdrop: true,
            ..Default::default()
        };
        render(&mut g, &cfg, Rgb::new(5, 5, 5), &noon(), &SysStats::default());
    }
}
