//! Cells to seed a field with.

/// A rectangle of cell states, row by row from the top left.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pattern {
    pub width: usize,
    pub height: usize,
    /// `width * height` states, row by row.
    pub cells: Vec<u8>,
}

/// Well-known patterns of Conway's Life, by name, in RLE.
pub const NAMED: &[(&str, &str)] = &[
    // Still lifes.
    ("block", "2o$2o!"),
    ("beehive", "b2o$o2bo$b2o!"),
    // Oscillators.
    ("blinker", "3o!"),
    ("toad", "b3o$3o!"),
    ("beacon", "2o$2o$2b2o$2b2o!"),
    ("pulsar", "2b3o3b3o2b2$o4bobo4bo$o4bobo4bo$o4bobo4bo$2b3o3b3o2b2$2b3o3b3o2b$o4bobo4bo$o4bobo4bo$o4bobo4bo2$2b3o3b3o!"),
    // Spaceships: the glider (c/4) goes down and to the right as written;
    // the lightweight spaceship (c/2) goes to the left.
    ("glider", "bo$2bo$3o!"),
    ("lwss", "bo2bo$o4b$o3bo$4o!"),
    // Methuselahs: small seeds that run for a long time.
    ("r_pentomino", "b2o$2o$bo!"),
    ("acorn", "bo$3bo$2o2b3o!"),
    ("diehard", "6bo$2o$bo3b3o!"),
    // Gosper's glider gun (1970): a glider every 30 generations.
    (
        "gosper_gun",
        "24bo$22bobo$12b2o6b2o12b2o$11bo3bo4b2o12b2o$2o8bo5bo3b2o$2o8bo3bob2o4bobo$10bo5bo7bo$11bo3bo$12b2o!",
    ),
];

impl Pattern {
    /// A pattern by its name in [`NAMED`], or else read as RLE.
    pub fn parse(text: &str) -> Result<Pattern, String> {
        let name = text.trim().to_ascii_lowercase();
        match NAMED.iter().find(|(known, _)| *known == name) {
            Some((_, rle)) => Pattern::from_rle(rle),
            None => Pattern::from_rle(text).map_err(|error| {
                let names: Vec<&str> = NAMED.iter().map(|(name, _)| *name).collect();
                format!("{error}; or name one of {}", names.join(", "))
            }),
        }
    }

    /// Read run-length encoded cells, the format of the Life community and of
    /// Golly. `b` (or `.`) is a dead cell, `o` a live one, `A` to `X` the
    /// states 1 to 24 of a rule with more states; `$` ends a row, `!` ends the
    /// pattern, and a number before a tag repeats it. Lines that start with
    /// `#` and the `x = .., y = ..` header are skipped.
    pub fn from_rle(text: &str) -> Result<Pattern, String> {
        let mut rows: Vec<Vec<u8>> = vec![Vec::new()];
        let mut count: Option<usize> = None;
        let mut ended = false;
        let body = text
            .lines()
            .map(str::trim)
            .filter(|line| !line.starts_with('#') && !(line.starts_with('x') && line.contains('=')));
        'lines: for line in body {
            for ch in line.chars() {
                if ch.is_whitespace() {
                    continue;
                }
                if let Some(digit) = ch.to_digit(10) {
                    count = Some(count.unwrap_or(0).saturating_mul(10).saturating_add(digit as usize));
                    if count.is_some_and(|n| n > 4096) {
                        return Err("a run is longer than 4096 cells".into());
                    }
                    continue;
                }
                let run = count.take().unwrap_or(1);
                let state = match ch {
                    'b' | '.' => 0,
                    'o' => 1,
                    'A'..='X' => ch as u8 - b'A' + 1,
                    '$' => {
                        rows.extend(std::iter::repeat_with(Vec::new).take(run));
                        continue;
                    }
                    '!' => {
                        ended = true;
                        break 'lines;
                    }
                    other => return Err(format!("`{other}` is not a cell of an RLE pattern (b, o, A to X, $, !)")),
                };
                rows.last_mut().expect("there is a row").extend(std::iter::repeat_n(state, run));
            }
        }
        if count.is_some() {
            return Err("an RLE pattern ends with a number and no cell".into());
        }
        if !ended && rows.iter().all(Vec::is_empty) {
            return Err("an empty pattern".into());
        }
        // A last `$` before `!` is not a row.
        while rows.len() > 1 && rows.last().is_some_and(Vec::is_empty) {
            rows.pop();
        }
        let width = rows.iter().map(Vec::len).max().unwrap_or(0);
        if width == 0 {
            return Err("a pattern with no cells".into());
        }
        let height = rows.len();
        let mut cells = vec![0; width * height];
        for (y, row) in rows.iter().enumerate() {
            cells[y * width..y * width + row.len()].copy_from_slice(row);
        }
        Ok(Pattern { width, height, cells })
    }

    /// The state at `(x, y)`; 0 outside.
    pub fn get(&self, x: usize, y: usize) -> u8 {
        if x < self.width && y < self.height { self.cells[y * self.width + x] } else { 0 }
    }

    /// The pattern turned `quarter_turns` times a quarter turn clockwise.
    pub fn turned(&self, quarter_turns: u8) -> Pattern {
        let mut pattern = self.clone();
        for _ in 0..quarter_turns % 4 {
            let (w, h) = (pattern.width, pattern.height);
            let mut cells = vec![0; w * h];
            // (x, y) goes to (h - 1 - y, x) in a pattern `h` wide.
            for y in 0..h {
                for x in 0..w {
                    cells[x * h + (h - 1 - y)] = pattern.cells[y * w + x];
                }
            }
            pattern = Pattern { width: h, height: w, cells };
        }
        pattern
    }

    /// The pattern mirrored left to right.
    pub fn mirrored(&self) -> Pattern {
        let mut cells = self.cells.clone();
        for row in cells.chunks_mut(self.width) {
            row.reverse();
        }
        Pattern { cells, ..*self }
    }

    /// How many cells are not dead.
    pub fn population(&self) -> usize {
        self.cells.iter().filter(|state| **state != 0).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rle_reads_runs_rows_and_states() {
        let glider = Pattern::parse("glider").unwrap();
        assert_eq!((glider.width, glider.height), (3, 3));
        assert_eq!(glider.cells, vec![0, 1, 0, 0, 0, 1, 1, 1, 1]);
        // A header, a comment, a blank row (`2$`) and more states.
        let text = "#N sample\nx = 3, y = 3, rule = B2/S/C3\nA.B2$3A!";
        let read = Pattern::from_rle(text).unwrap();
        assert_eq!((read.width, read.height), (3, 3));
        assert_eq!(read.cells, vec![1, 0, 2, 0, 0, 0, 1, 1, 1]);
        assert!(Pattern::parse("2q!").unwrap_err().contains("gosper_gun"), "a bad pattern lists the names");
    }

    #[test]
    fn a_pattern_turns_and_mirrors() {
        let l = Pattern::from_rle("o$o$2o!").unwrap();
        let turned = l.turned(1);
        assert_eq!((turned.width, turned.height), (3, 2));
        assert_eq!(turned.cells, vec![1, 1, 1, 1, 0, 0]);
        assert_eq!(l.turned(4), l);
        assert_eq!(l.mirrored().cells, vec![0, 1, 0, 1, 1, 1]);
        for (name, _) in NAMED {
            let pattern = Pattern::parse(name).unwrap();
            assert_eq!(pattern.turned(2).turned(2), pattern, "{name}");
            assert_eq!(pattern.turned(1).population(), pattern.population(), "{name}");
        }
    }
}
