//! The grid of cells and its generations.

use crate::{mix, Pattern, Rule};

/// What is past the edge of a field.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Edges {
    /// The field is a torus: past the right edge is the left edge, past the
    /// top is the bottom. A wrapped field also tiles without a seam.
    #[default]
    Wrap,
    /// Dead cells, which no rule makes live: a glider leaves the field.
    Dead,
}

/// What a one-dimensional field does when its rows are full.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Growth {
    /// Each new generation goes in at the bottom and the oldest row leaves
    /// at the top.
    #[default]
    Scroll,
    /// The field stops: the last row is the last generation it shows.
    Fill,
}

/// A grid of cells under one rule.
///
/// A two-dimensional field is one generation. A one-dimensional field
/// ([`Rule::Elementary`]) is its history: row 0 is the oldest generation it
/// shows, and each step writes the next generation in the row under the
/// newest.
#[derive(Clone, Debug)]
pub struct Field {
    width: usize,
    height: usize,
    rule: Rule,
    edges: Edges,
    growth: Growth,
    cells: Vec<u8>,
    next: Vec<u8>,
    generation: u64,
    /// One-dimensional: how many rows have a generation.
    rows: usize,
}

impl Field {
    /// An empty field `width` by `height` (each at least 1).
    pub fn new(width: usize, height: usize, rule: Rule, edges: Edges) -> Field {
        let (width, height) = (width.max(1), height.max(1));
        Field {
            width,
            height,
            rule,
            edges,
            growth: Growth::default(),
            cells: vec![0; width * height],
            next: vec![0; width * height],
            generation: 0,
            rows: 1,
        }
    }

    /// The same field with `growth` for its full rows.
    pub fn with_growth(mut self, growth: Growth) -> Field {
        self.growth = growth;
        self
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    pub fn rule(&self) -> Rule {
        self.rule
    }

    pub fn edges(&self) -> Edges {
        self.edges
    }

    /// How many steps since the field was last seeded.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Every cell, row by row from the top left.
    pub fn cells(&self) -> &[u8] {
        &self.cells
    }

    /// The state at `(x, y)`; 0 outside.
    pub fn get(&self, x: usize, y: usize) -> u8 {
        if x < self.width && y < self.height { self.cells[y * self.width + x] } else { 0 }
    }

    /// Set the cell at `(x, y)`, if it is in the field. A state the rule
    /// does not have becomes its last state.
    pub fn set(&mut self, x: usize, y: usize, state: u8) {
        if x < self.width && y < self.height {
            self.cells[y * self.width + x] = state.min(self.rule.states() - 1);
        }
    }

    /// Make every cell dead and start the generations again.
    pub fn clear(&mut self) {
        self.cells.fill(0);
        self.generation = 0;
        self.rows = 1;
    }

    /// How many cells are not dead.
    pub fn population(&self) -> usize {
        self.cells.iter().filter(|state| **state != 0).count()
    }

    /// Put `pattern` with its top left at `(x, y)`. Its dead cells do not
    /// change the field. On a wrapped field a pattern that goes past an edge
    /// comes in at the other; on a dead-edged one that part is lost. A
    /// one-dimensional field takes the pattern's first row into its first
    /// row.
    pub fn place(&mut self, pattern: &Pattern, x: i64, y: i64) {
        let rows = if self.rule.is_one_dimensional() { 1 } else { pattern.height };
        let y = if self.rule.is_one_dimensional() { 0 } else { y };
        for py in 0..rows {
            for px in 0..pattern.width {
                let state = pattern.get(px, py);
                if state == 0 {
                    continue;
                }
                if let Some((cx, cy)) = self.cell_at(x + px as i64, y + py as i64) {
                    self.set(cx, cy, state);
                }
            }
        }
    }

    /// Fill the field at random, from `seed`: each cell is live with the
    /// chance `density` (0 to 1). A cyclic rule's cells take each state
    /// with the same chance, and `density` is not read. A one-dimensional
    /// field fills its first row.
    pub fn soup(&mut self, density: f32, seed: u64) {
        let rows = if self.rule.is_one_dimensional() { 1 } else { self.height };
        let threshold = (density.clamp(0.0, 1.0) as f64 * u32::MAX as f64) as u64;
        let states = self.rule.states() as u64;
        let cyclic = matches!(self.rule, Rule::Cyclic { .. });
        for index in 0..rows * self.width {
            let roll = mix(seed ^ mix(index as u64));
            self.cells[index] = if cyclic {
                (roll % states) as u8
            } else {
                u8::from((roll >> 32) < threshold)
            };
        }
    }

    /// One live cell in the middle of the first row: how a one-dimensional
    /// rule is usually begun (rule 90 then draws a Sierpinski triangle).
    pub fn seed_centre(&mut self) {
        let x = self.width / 2;
        self.set(x, 0, 1);
    }

    /// A number for the cells of the field: two fields with one fingerprint
    /// almost surely have the same cells.
    pub fn fingerprint(&self) -> u64 {
        self.cells
            .chunks(8)
            .fold(0xCBF2_9CE4_8422_2325u64, |hash, chunk| {
                let mut word = [0u8; 8];
                word[..chunk.len()].copy_from_slice(chunk);
                mix(hash ^ u64::from_le_bytes(word))
            })
    }

    /// The next generation. False when the field did not change: a full
    /// field that [`Growth::Fill`]s, or a field with no change of a cell.
    pub fn step(&mut self) -> bool {
        let changed = match self.rule {
            Rule::Elementary { rule } => self.step_row(rule),
            _ => self.step_plane(),
        };
        if changed {
            self.generation += 1;
        }
        changed
    }

    fn step_row(&mut self, rule: u8) -> bool {
        let (w, newest) = (self.width, self.rows - 1);
        if self.rows == self.height && self.growth == Growth::Fill {
            return false;
        }
        let row: Vec<u8> = (0..w)
            .map(|x| {
                let at = |dx: i64| {
                    self.cell_at(x as i64 + dx, newest as i64).map_or(0, |(cx, _)| self.cells[newest * w + cx])
                };
                let index = (at(-1) << 2) | (at(0) << 1) | at(1);
                (rule >> index) & 1
            })
            .collect();
        if self.rows < self.height {
            self.cells[self.rows * w..(self.rows + 1) * w].copy_from_slice(&row);
            self.rows += 1;
        } else {
            self.cells.copy_within(w.., 0);
            let last = (self.height - 1) * w;
            self.cells[last..].copy_from_slice(&row);
        }
        true
    }

    fn step_plane(&mut self) -> bool {
        let (w, h) = (self.width, self.height);
        let mut changed = false;
        for y in 0..h {
            for x in 0..w {
                let state = self.cells[y * w + x];
                let next = match self.rule {
                    Rule::LifeLike { birth, survive } => {
                        let n = self.neighbours(x, y, 1);
                        let set = if state == 1 { survive } else { birth };
                        u8::from(set & (1 << n) != 0)
                    }
                    Rule::Generations { birth, survive, states } => match state {
                        0 => u8::from(birth & (1 << self.neighbours(x, y, 1)) != 0),
                        1 if survive & (1 << self.neighbours(x, y, 1)) != 0 => 1,
                        dying => (dying + 1) % states,
                    },
                    Rule::Cyclic { states, threshold } => {
                        let after = (state + 1) % states;
                        if self.neighbours(x, y, after) >= threshold as u32 { after } else { state }
                    }
                    Rule::Elementary { .. } => unreachable!("a row is stepped by `step_row`"),
                };
                changed |= next != state;
                self.next[y * w + x] = next;
            }
        }
        std::mem::swap(&mut self.cells, &mut self.next);
        changed
    }

    /// How many of the eight cells around `(x, y)` are in `state`.
    fn neighbours(&self, x: usize, y: usize, state: u8) -> u32 {
        let mut count = 0;
        for dy in -1..=1i64 {
            for dx in -1..=1i64 {
                if (dx, dy) == (0, 0) {
                    continue;
                }
                if let Some((cx, cy)) = self.cell_at(x as i64 + dx, y as i64 + dy) {
                    count += u32::from(self.cells[cy * self.width + cx] == state);
                }
            }
        }
        count
    }

    /// The cell at `(x, y)` past the edges: wrapped, or none.
    fn cell_at(&self, x: i64, y: i64) -> Option<(usize, usize)> {
        let (w, h) = (self.width as i64, self.height as i64);
        match self.edges {
            Edges::Wrap => Some((x.rem_euclid(w) as usize, y.rem_euclid(h) as usize)),
            Edges::Dead => ((0..w).contains(&x) && (0..h).contains(&y)).then_some((x as usize, y as usize)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn life(width: usize, height: usize, edges: Edges) -> Field {
        Field::new(width, height, Rule::LIFE, edges)
    }

    fn live_cells(field: &Field) -> Vec<(usize, usize)> {
        let mut live = Vec::new();
        for y in 0..field.height() {
            for x in 0..field.width() {
                if field.get(x, y) == 1 {
                    live.push((x, y));
                }
            }
        }
        live
    }

    #[test]
    fn a_blinker_turns_and_a_block_stays() {
        let mut field = life(8, 8, Edges::Dead);
        field.place(&Pattern::parse("blinker").unwrap(), 2, 3);
        field.place(&Pattern::parse("block").unwrap(), 6, 6);
        let start = live_cells(&field);
        field.step();
        assert_eq!(live_cells(&field), vec![(3, 2), (3, 3), (3, 4), (6, 6), (7, 6), (6, 7), (7, 7)]);
        field.step();
        assert_eq!(live_cells(&field), start);
        assert_eq!(field.generation(), 2);
    }

    #[test]
    fn a_glider_crosses_a_wrapped_field_and_leaves_a_dead_edged_one() {
        let glider = Pattern::parse("glider").unwrap();
        let mut wrapped = life(10, 10, Edges::Wrap);
        wrapped.place(&glider, 0, 0);
        let start = live_cells(&wrapped);
        for _ in 0..4 {
            wrapped.step();
        }
        let mut moved: Vec<_> = start.iter().map(|(x, y)| ((x + 1) % 10, (y + 1) % 10)).collect();
        moved.sort_by_key(|(x, y)| (*y, *x));
        assert_eq!(live_cells(&wrapped), moved, "one cell down and right in four generations");
        // Forty generations bring it round the torus to where it began.
        for _ in 4..40 {
            wrapped.step();
        }
        assert_eq!(live_cells(&wrapped), start);

        let mut dead = life(10, 10, Edges::Dead);
        dead.place(&glider, 0, 0);
        for _ in 0..60 {
            dead.step();
        }
        // It runs into the corner and becomes a block, a still life.
        assert_eq!(dead.population(), 4);
    }

    #[test]
    fn the_named_patterns_do_what_they_are_known_for() {
        // The pulsar has period 3; the lightweight spaceship moves two cells
        // in four generations, to the left as written.
        let mut pulsar = life(17, 17, Edges::Dead);
        pulsar.place(&Pattern::parse("pulsar").unwrap(), 2, 2);
        let start = pulsar.fingerprint();
        pulsar.step();
        pulsar.step();
        assert_ne!(pulsar.fingerprint(), start);
        pulsar.step();
        assert_eq!(pulsar.fingerprint(), start, "the pulsar is back after three generations");

        let mut ship = life(20, 8, Edges::Dead);
        ship.place(&Pattern::parse("lwss").unwrap(), 10, 2);
        let start = live_cells(&ship);
        for _ in 0..4 {
            ship.step();
        }
        let mut moved: Vec<_> = start.iter().map(|(x, y)| (x - 2, *y)).collect();
        moved.sort();
        let mut now = live_cells(&ship);
        now.sort();
        assert_eq!(now, moved);

        // Gosper's gun is back after 30 generations with one glider more.
        let mut gun = life(60, 40, Edges::Dead);
        gun.place(&Pattern::parse("gosper_gun").unwrap(), 1, 1);
        assert_eq!(gun.population(), 36);
        for _ in 0..30 {
            gun.step();
        }
        assert_eq!(gun.population(), 36 + 5);
    }

    #[test]
    fn rule_90_draws_a_sierpinski_triangle_and_fills_or_scrolls() {
        let mut field = Field::new(63, 32, Rule::Elementary { rule: 90 }, Edges::Dead).with_growth(Growth::Fill);
        field.seed_centre();
        for _ in 0..31 {
            assert!(field.step());
        }
        assert!(!field.step(), "a full field that fills stops");
        // Row n of rule 90 from one cell has 2^(number of ones in n) live cells.
        for n in 0..32 {
            let live = (0..63).filter(|x| field.get(*x, n) == 1).count();
            assert_eq!(live, 1 << (n as u32).count_ones(), "row {n}");
        }
        let mut scrolled = Field::new(63, 32, Rule::Elementary { rule: 90 }, Edges::Dead);
        scrolled.seed_centre();
        for _ in 0..32 {
            assert!(scrolled.step());
        }
        assert_eq!(scrolled.get(31, 0), 0, "the first row has scrolled off");
        assert_eq!((0..63).filter(|x| scrolled.get(*x, 0) == 1).count(), 2, "row 0 shows generation 1");
    }

    #[test]
    fn a_generations_cell_dies_through_its_dying_states() {
        // Brian's Brain: a live cell is never kept, so it goes 1, 2, 0.
        let mut field = Field::new(6, 6, Rule::parse("brians_brain").unwrap(), Edges::Dead);
        field.set(1, 1, 1);
        field.step();
        assert_eq!(field.get(1, 1), 2);
        field.step();
        assert_eq!(field.get(1, 1), 0);
        // Two live cells side by side make the cells above and below them.
        let mut pair = Field::new(6, 6, Rule::parse("brians_brain").unwrap(), Edges::Dead);
        pair.set(2, 2, 1);
        pair.set(3, 2, 1);
        pair.step();
        assert_eq!([pair.get(2, 1), pair.get(3, 1), pair.get(2, 3), pair.get(3, 3)], [1; 4]);
        assert_eq!([pair.get(2, 2), pair.get(3, 2)], [2; 2]);
    }

    #[test]
    fn a_cyclic_cell_takes_the_next_state_from_its_neighbours() {
        let mut field = Field::new(3, 3, Rule::Cyclic { states: 4, threshold: 2 }, Edges::Dead);
        field.set(0, 0, 1);
        field.set(1, 0, 1);
        field.step();
        // The centre has two neighbours in state 1, the next after its 0.
        assert_eq!(field.get(1, 1), 1);
        // A corner with one such neighbour stays.
        assert_eq!(field.get(2, 2), 0);
    }

    #[test]
    fn a_soup_is_the_same_for_one_seed_and_near_its_density() {
        let mut a = life(64, 64, Edges::Wrap);
        let mut b = life(64, 64, Edges::Wrap);
        a.soup(0.3, 7);
        b.soup(0.3, 7);
        assert_eq!(a.cells(), b.cells());
        let density = a.population() as f32 / (64.0 * 64.0);
        assert!((density - 0.3).abs() < 0.03, "{density}");
        b.soup(0.3, 8);
        assert_ne!(a.cells(), b.cells(), "another seed, another soup");
    }
}
