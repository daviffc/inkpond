//! Software rasterizer: turns a character grid into 32-bit pixels using the
//! public-domain font8x8 glyphs. Only changed cells are redrawn.

use crate::color::Rgb;
use crate::grid::{Cell, Grid};
use font8x8::legacy::BASIC_LEGACY;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Framebuffer {
    width: u32,
    height: u32,
    /// Row-major, top-down, `0x00RRGGBB`.
    pixels: Vec<u32>,
}

impl Framebuffer {
    pub fn new(width: u32, height: u32, fill: Rgb) -> Self {
        Framebuffer { width, height, pixels: vec![fill.to_xrgb(); width as usize * height as usize] }
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn pixels(&self) -> &[u32] {
        &self.pixels
    }

    pub fn pixel(&self, x: u32, y: u32) -> u32 {
        self.pixels[(y * self.width + x) as usize]
    }

    pub fn fill(&mut self, c: Rgb) {
        self.pixels.fill(c.to_xrgb());
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

impl Rect {
    pub fn area(&self) -> u64 {
        self.w as u64 * self.h as u64
    }
}

pub fn glyph(ch: u8) -> [u8; 8] {
    BASIC_LEGACY[(ch & 0x7F) as usize]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rasterizer {
    scale: u32,
    line_gap: u32,
    background: Rgb,
}

impl Rasterizer {
    pub fn new(scale: u32, line_gap: u32, background: Rgb) -> Self {
        Rasterizer { scale: scale.max(1), line_gap, background }
    }

    pub fn cell_w(&self) -> u32 {
        8 * self.scale
    }

    pub fn cell_h(&self) -> u32 {
        (8 + self.line_gap) * self.scale
    }

    /// Height / width of a cell; maps world units to rows.
    pub fn aspect(&self) -> f32 {
        self.cell_h() as f32 / self.cell_w() as f32
    }

    pub fn grid_dims(&self, width: u32, height: u32) -> (usize, usize) {
        ((width / self.cell_w()) as usize, (height / self.cell_h()) as usize)
    }

    pub fn draw_cell(&self, fb: &mut Framebuffer, col: usize, row: usize, cell: Cell) {
        let (cw, ch) = (self.cell_w(), self.cell_h());
        let (x0, y0) = (col as u32 * cw, row as u32 * ch);
        if x0 + cw > fb.width || y0 + ch > fb.height {
            return;
        }
        let bg = self.background.to_xrgb();
        let fg = cell.fg.to_xrgb();
        let bits = if cell.is_blank() { [0u8; 8] } else { glyph(cell.ch) };
        let w = fb.width as usize;
        for py in 0..ch {
            let gy = py / self.scale;
            let row_bits = if gy < 8 { bits[gy as usize] } else { 0 };
            let start = (y0 + py) as usize * w + x0 as usize;
            let line = &mut fb.pixels[start..start + cw as usize];
            for (px, out) in line.iter_mut().enumerate() {
                let gx = px as u32 / self.scale;
                *out = if row_bits >> gx & 1 == 1 { fg } else { bg };
            }
        }
    }

    pub fn draw_full(&self, fb: &mut Framebuffer, grid: &Grid) {
        fb.fill(self.background);
        for row in 0..grid.rows() {
            for col in 0..grid.cols() {
                let cell = grid.cells()[row * grid.cols() + col];
                if !cell.is_blank() {
                    self.draw_cell(fb, col, row, cell);
                }
            }
        }
    }

    /// Redraws cells that differ between `prev` and `next` and returns the pixel rects touched.
    pub fn draw_diff(&self, fb: &mut Framebuffer, prev: &Grid, next: &Grid) -> Vec<Rect> {
        let spans = prev.diff_spans(next);
        let mut rects = Vec::with_capacity(spans.len());
        for s in spans {
            for col in s.start..s.end {
                self.draw_cell(fb, col, s.row, next.cells()[s.row * next.cols() + col]);
            }
            rects.push(Rect {
                x: s.start as u32 * self.cell_w(),
                y: s.row as u32 * self.cell_h(),
                w: (s.end - s.start) as u32 * self.cell_w(),
                h: self.cell_h(),
            });
        }
        rects
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BG: Rgb = Rgb::new(1, 2, 3);
    const FG: Rgb = Rgb::new(200, 100, 50);

    #[test]
    fn dims_and_aspect() {
        let r = Rasterizer::new(2, 4, BG);
        assert_eq!((r.cell_w(), r.cell_h()), (16, 24));
        assert_eq!(r.grid_dims(1920, 1080), (120, 45));
        assert_eq!(r.aspect(), 1.5);
        assert_eq!(Rasterizer::new(0, 0, BG).cell_w(), 8);
    }

    #[test]
    fn glyph_pixels_match_font() {
        let r = Rasterizer::new(1, 0, BG);
        let mut fb = Framebuffer::new(8, 8, BG);
        r.draw_cell(&mut fb, 0, 0, Cell::new(b'A', FG));
        let g = glyph(b'A');
        for y in 0..8 {
            for x in 0..8 {
                let want = if g[y] >> x & 1 == 1 { FG.to_xrgb() } else { BG.to_xrgb() };
                assert_eq!(fb.pixel(x as u32, y as u32), want);
            }
        }
    }

    #[test]
    fn scaling_replicates_pixels_and_gap_is_background() {
        let r = Rasterizer::new(2, 2, BG);
        let mut fb = Framebuffer::new(16, 20, BG);
        r.draw_cell(&mut fb, 0, 0, Cell::new(b'#', FG));
        for y in 0..16 {
            for x in 0..16 {
                assert_eq!(fb.pixel(x, y), fb.pixel(x / 2 * 2, y / 2 * 2));
            }
        }
        for y in 16..20 {
            for x in 0..16 {
                assert_eq!(fb.pixel(x, y), BG.to_xrgb());
            }
        }
    }

    #[test]
    fn partially_outside_cell_is_skipped() {
        let r = Rasterizer::new(1, 0, BG);
        let mut fb = Framebuffer::new(12, 8, BG);
        r.draw_cell(&mut fb, 1, 0, Cell::new(b'#', FG));
        assert!(fb.pixels().iter().all(|&p| p == BG.to_xrgb()));
    }

    #[test]
    fn diff_draw_equals_full_draw() {
        let r = Rasterizer::new(1, 4, BG);
        let mut a = Grid::new(10, 4);
        a.put_str(0, 0, "hello", FG);
        let mut b = a.clone();
        b.put_str(2, 1, "koi", FG);
        b.put_str(0, 0, "  ", FG);
        let (w, h) = (80, 48);
        let mut incremental = Framebuffer::new(w, h, BG);
        r.draw_full(&mut incremental, &a);
        let rects = r.draw_diff(&mut incremental, &a, &b);
        let mut full = Framebuffer::new(w, h, BG);
        r.draw_full(&mut full, &b);
        assert_eq!(incremental, full);
        assert_eq!(rects.len(), 2);
        assert_eq!(rects[0], Rect { x: 0, y: 0, w: 16, h: 12 });
    }

    #[test]
    fn unchanged_frame_touches_nothing() {
        let r = Rasterizer::new(1, 0, BG);
        let mut g = Grid::new(4, 4);
        g.put_str(0, 0, "abcd", FG);
        let mut fb = Framebuffer::new(32, 32, BG);
        assert!(r.draw_diff(&mut fb, &g, &g).is_empty());
    }
}
