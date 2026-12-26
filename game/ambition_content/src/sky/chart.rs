//! The charts of space (`chart.ron`), one for each dimension: where its planets
//! are, and the fields of rocks between them. A field states how thick it is and a seed; its rocks
//! are made cell by cell, each cell from the seed and its own place, so the
//! same chart always gives the same rocks.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use ambition_platformer2d_core as ae;

const TEXT: &str = include_str!("chart.ron");
/// The side of a cell.
const CELL: f32 = 1000.0;
/// How near two rocks come to each other.
const APART: f32 = 60.0;

#[derive(Clone, Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chart {
    /// How near a rock may be to the line between two planets.
    pub lane: f32,
    pub shapes: BTreeMap<String, Shape>,
    /// Each space, by the address of its room.
    pub spaces: BTreeMap<String, Space>,
}

/// The space of one dimension.
#[derive(Clone, Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Space {
    /// How large the room is.
    pub size: [f32; 2],
    /// Where the middle of each planet is, by the address of its sky.
    pub planets: BTreeMap<String, [f32; 2]>,
    #[serde(default)]
    pub giant: Option<Giant>,
    pub fields: Vec<Field>,
}

/// The planet that the others go round: a picture, not a place.
#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Giant {
    pub at: [f32; 2],
    /// The side of its art, which is square and mostly clear.
    pub side: f32,
}

/// A shape that a rock can have.
#[derive(Clone, Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shape {
    /// Its prop sheet.
    pub art: String,
    /// How tall it is by its width.
    pub tall: f32,
}

/// A round or long cloud of rocks.
#[derive(Clone, Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Field {
    pub id: String,
    pub seed: u64,
    pub middle: [f32; 2],
    /// How far it goes from the middle, across and up.
    pub reach: [f32; 2],
    /// How many rocks a cell has, on average, at the middle. The edge has none.
    pub rocks: f32,
    /// The least and the most width of a rock.
    pub width: [f32; 2],
    /// The shapes of its rocks ([`Chart::shapes`]).
    pub shapes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rock {
    pub id: String,
    pub at: ae::Vec2,
    pub width: f32,
    pub shape: String,
    pub flip: bool,
}

/// The game's chart.
pub fn chart() -> &'static Chart {
    static CHART: OnceLock<Chart> = OnceLock::new();
    CHART.get_or_init(|| ron::from_str(TEXT).unwrap_or_else(|error| panic!("the chart of space does not read: {error}")))
}

/// The numbers of one cell: a splitmix64 sequence, each in `0.0..1.0`.
struct Draw(u64);

impl Draw {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        // The top 24 bits: all of them fit an f32.
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }
}

impl Space {
    /// Every rock of this space, clear of the planets' pull (`wells`: middle
    /// and reach), of the lanes between the planets (`lane`) and of each other.
    pub fn rocks(&self, lane: f32, wells: &[(ae::Vec2, f32)]) -> Vec<Rock> {
        let mut rocks: Vec<Rock> = Vec::new();
        for field in &self.fields {
            let [middle, reach] = [field.middle, field.reach].map(ae::Vec2::from);
            let cells = |axis: usize| {
                let (from, to) = (middle[axis] - reach[axis], middle[axis] + reach[axis]);
                (from / CELL).floor() as i64..(to / CELL).ceil() as i64
            };
            for across in cells(0) {
                for down in cells(1) {
                    let corner = ae::Vec2::new(across as f32, down as f32) * CELL;
                    let place = (across as u64) << 32 ^ (down as u64 & 0xFFFF_FFFF);
                    let mut draw = Draw(field.seed ^ place.wrapping_mul(0xD6E8_FEB8_6659_FD93));
                    let thick = 1.0 - ((corner + ae::Vec2::splat(CELL * 0.5) - middle) / reach).length();
                    let count = (field.rocks * thick.max(0.0) * 2.0 * draw.next()).round() as usize;
                    for nth in 0..count {
                        let at = corner + ae::Vec2::new(draw.next(), draw.next()) * CELL;
                        // More small ones than large ones.
                        let width = field.width[0] + (field.width[1] - field.width[0]) * draw.next().powi(3);
                        let shape = field.shapes[(draw.next() * field.shapes.len() as f32) as usize].clone();
                        let flip = draw.next() < 0.5;
                        let rock = Rock {
                            id: format!("{}/{across}_{down}_{nth}", field.id),
                            at,
                            width,
                            shape,
                            flip,
                        };
                        if self.is_clear(&rock, lane, wells, &rocks) {
                            rocks.push(rock);
                        }
                    }
                }
            }
        }
        rocks
    }

    fn is_clear(&self, rock: &Rock, lane: f32, wells: &[(ae::Vec2, f32)], rocks: &[Rock]) -> bool {
        let half = rock.width * 0.5;
        let inside = |at: f32, size: f32| (half..size - half).contains(&at);
        inside(rock.at.x, self.size[0])
            && inside(rock.at.y, self.size[1])
            && wells.iter().all(|(middle, reach)| middle.distance(rock.at) > reach + rock.width)
            && wells.iter().enumerate().all(|(nth, (from, _))| {
                wells[nth + 1..].iter().all(|(to, _)| off_line(rock.at, *from, *to) > lane + half)
            })
            && rocks.iter().all(|other| other.at.distance(rock.at) > (other.width + rock.width) * 0.5 + APART)
    }
}

/// How far `at` is from the line from `from` to `to`.
fn off_line(at: ae::Vec2, from: ae::Vec2, to: ae::Vec2) -> f32 {
    let along = to - from;
    let share = ((at - from).dot(along) / along.length_squared()).clamp(0.0, 1.0);
    at.distance(from + along * share)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wells(space: &Space) -> Vec<(ae::Vec2, f32)> {
        space.planets.values().map(|at| (ae::Vec2::from(*at), 6400.0)).collect()
    }

    #[test]
    fn each_field_names_shapes_that_the_chart_has() {
        for field in chart().spaces.values().flat_map(|space| &space.fields) {
            for shape in &field.shapes {
                assert!(chart().shapes.contains_key(shape), "{} has no shape `{shape}`", field.id);
            }
        }
    }

    #[test]
    fn the_chart_gives_the_same_rocks_each_time_and_each_field_has_some() {
        for space in chart().spaces.values() {
            let rocks = space.rocks(chart().lane, &wells(space));
            assert_eq!(rocks, space.rocks(chart().lane, &wells(space)));
            for field in &space.fields {
                let own = rocks.iter().filter(|rock| rock.id.starts_with(&format!("{}/", field.id))).count();
                assert!((12..400).contains(&own), "{} has {own} rocks", field.id);
            }
        }
    }

    /// A traveler who flies at a planet meets no rock, wherever they left the
    /// other one.
    #[test]
    fn the_lane_between_the_planets_is_clear() {
        for space in chart().spaces.values() {
            let wells = wells(space);
            for rock in space.rocks(chart().lane, &wells) {
                for (nth, (from, _)) in wells.iter().enumerate() {
                    for (to, _) in &wells[nth + 1..] {
                        let off = off_line(rock.at, *from, *to) - rock.width * 0.5;
                        assert!(off > chart().lane, "{rock:?} is {off} from a lane");
                    }
                }
            }
        }
    }
}
