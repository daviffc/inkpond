use crate::color::Rgb;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub ch: u8,
    pub fg: Rgb,
}

impl Cell {
    pub const BLANK: Cell = Cell { ch: b' ', fg: Rgb::new(0, 0, 0) };

    pub const fn new(ch: u8, fg: Rgb) -> Self {
        Cell { ch, fg }
    }

    pub fn is_blank(&self) -> bool {
        self.ch == b' '
    }

    /// Two cells produce identical pixels: blanks match regardless of color.
    pub fn looks_like(&self, o: &Cell) -> bool {
        (self.is_blank() && o.is_blank()) || self == o
    }
}

/// A run of changed cells on one row, `start..end`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub row: usize,
    pub start: usize,
    pub end: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grid {
    cols: usize,
    rows: usize,
    cells: Vec<Cell>,
}

impl Grid {
    pub fn new(cols: usize, rows: usize) -> Self {
        Grid { cols, rows, cells: vec![Cell::BLANK; cols * rows] }
    }

    pub fn cols(&self) -> usize {
        self.cols
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        if x < 0 || y < 0 || x as usize >= self.cols || y as usize >= self.rows {
            None
        } else {
            Some(y as usize * self.cols + x as usize)
        }
    }

    pub fn get(&self, x: i32, y: i32) -> Option<Cell> {
        self.index(x, y).map(|i| self.cells[i])
    }

    /// Out-of-bounds writes are ignored, so callers can draw partially visible shapes.
    pub fn set(&mut self, x: i32, y: i32, cell: Cell) {
        if let Some(i) = self.index(x, y) {
            self.cells[i] = cell;
        }
    }

    pub fn fill(&mut self, cell: Cell) {
        self.cells.fill(cell);
    }

    pub fn copy_from(&mut self, other: &Grid) {
        if self.cols == other.cols && self.rows == other.rows {
            self.cells.copy_from_slice(&other.cells);
        } else {
            *self = other.clone();
        }
    }

    /// Writes ASCII text; non-ASCII characters become `?`. Returns the number of cells used.
    pub fn put_str(&mut self, x: i32, y: i32, text: &str, fg: Rgb) -> usize {
        let mut n = 0;
        for (i, c) in text.chars().enumerate() {
            let ch = if c.is_ascii() && !c.is_ascii_control() { c as u8 } else { b'?' };
            self.set(x + i as i32, y, Cell::new(ch, fg));
            n += 1;
        }
        n
    }

    /// Changed runs between `self` (previous frame) and `next`. A size change marks everything.
    pub fn diff_spans(&self, next: &Grid) -> Vec<Span> {
        if self.cols != next.cols || self.rows != next.rows {
            return (0..next.rows).map(|row| Span { row, start: 0, end: next.cols }).collect();
        }
        let mut spans = Vec::new();
        for row in 0..self.rows {
            let base = row * self.cols;
            let mut col = 0;
            while col < self.cols {
                if self.cells[base + col].looks_like(&next.cells[base + col]) {
                    col += 1;
                    continue;
                }
                let start = col;
                while col < self.cols && !self.cells[base + col].looks_like(&next.cells[base + col]) {
                    col += 1;
                }
                spans.push(Span { row, start, end: col });
            }
        }
        spans
    }

    /// Plain-text dump, one line per row. Used by tests and the terminal preview.
    pub fn to_text(&self) -> String {
        let mut s = String::with_capacity((self.cols + 1) * self.rows);
        for row in self.cells.chunks(self.cols.max(1)) {
            s.extend(row.iter().map(|c| c.ch as char));
            s.push('\n');
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: Rgb = Rgb::new(255, 255, 255);

    #[test]
    fn set_get_and_bounds() {
        let mut g = Grid::new(4, 3);
        g.set(1, 2, Cell::new(b'x', W));
        assert_eq!(g.get(1, 2), Some(Cell::new(b'x', W)));
        g.set(-1, 0, Cell::new(b'y', W));
        g.set(4, 0, Cell::new(b'y', W));
        g.set(0, 3, Cell::new(b'y', W));
        assert_eq!(g.get(4, 0), None);
        assert!(g.cells().iter().filter(|c| !c.is_blank()).count() == 1);
    }

    #[test]
    fn put_str_clips_and_replaces_non_ascii() {
        let mut g = Grid::new(5, 1);
        assert_eq!(g.put_str(2, 0, "aé!x", W), 4);
        assert_eq!(g.to_text(), "  a?!\n");
    }

    #[test]
    fn diff_finds_runs() {
        let a = Grid::new(6, 2);
        let mut b = a.clone();
        b.set(1, 0, Cell::new(b'a', W));
        b.set(2, 0, Cell::new(b'b', W));
        b.set(5, 0, Cell::new(b'c', W));
        b.set(0, 1, Cell::new(b'd', W));
        assert_eq!(
            a.diff_spans(&b),
            vec![
                Span { row: 0, start: 1, end: 3 },
                Span { row: 0, start: 5, end: 6 },
                Span { row: 1, start: 0, end: 1 },
            ]
        );
        assert!(b.diff_spans(&b).is_empty());
    }

    #[test]
    fn blanks_with_different_colors_are_not_dirty() {
        let a = Grid::new(3, 1);
        let mut b = a.clone();
        b.set(0, 0, Cell::new(b' ', W));
        assert!(a.diff_spans(&b).is_empty());
    }

    #[test]
    fn resize_marks_everything() {
        let a = Grid::new(3, 1);
        let b = Grid::new(2, 2);
        assert_eq!(a.diff_spans(&b).len(), 2);
    }

    #[test]
    fn copy_from_handles_size_change() {
        let mut a = Grid::new(1, 1);
        let mut b = Grid::new(2, 2);
        b.set(1, 1, Cell::new(b'z', W));
        a.copy_from(&b);
        assert_eq!(a, b);
    }
}
