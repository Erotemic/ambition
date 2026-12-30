//! The height of the visible ground. Each room list has one set of profiles.

use super::{PLANETS, Ring};
use ambition_platformer2d_world::rooms::SharedRooms;

pub(crate) const GROUND_PIECES: usize = 1024;

impl Ring<'_> {
    fn profile(&self, columns: usize) -> Vec<f32> {
        let mut raw = vec![0.0; columns];
        let step = self.width as f32 / columns as f32;
        for piece in self.pieces() {
            let plot = piece.rooms[0].0;
            let floor = plot.floor();
            let [start, end] = piece
                .span
                .map(|x| ((x - self.west) as f32 / step).ceil() as usize);
            for i in start..end.min(columns) {
                let x = (self.west - plot.left) as f32 + i as f32 * step;
                if let Some(y) = plot.ground_at(x) {
                    raw[i] = ((floor - y) / self.scale()).clamp(-60.0, 160.0);
                }
            }
        }
        (0..columns)
            .map(|i| (raw[(i + columns - 1) % columns] + raw[i] + raw[(i + 1) % columns]) / 3.0)
            .collect()
    }
}

#[derive(Default)]
pub(crate) struct Profiles {
    rooms: Option<SharedRooms>,
    heights: [Vec<f32>; PLANETS.len()],
}

impl Profiles {
    pub(crate) fn refresh(&mut self, rooms: &SharedRooms) -> bool {
        if self
            .rooms
            .as_ref()
            .is_some_and(|old| old.is_the_list_of(rooms))
        {
            return false;
        }
        self.heights = std::array::from_fn(|index| {
            Ring::of(&PLANETS[index], rooms.iter())
                .map(|ring| ring.profile(GROUND_PIECES))
                .unwrap_or_default()
        });
        self.rooms = Some(rooms.clone());
        true
    }

    pub(crate) fn at(&self, index: usize, x: f32) -> f32 {
        let heights = &self.heights[index];
        if heights.is_empty() {
            return 0.0;
        }
        let planet = &PLANETS[index];
        let column =
            (x - planet.home_x()).rem_euclid(planet.ring) * heights.len() as f32 / planet.ring;
        let i = column as usize % heights.len();
        heights[i] + (heights[(i + 1) % heights.len()] - heights[i]) * column.fract()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sky::{GROUND_Y, PropSpec, RoomSpec, ae, picture};

    #[test]
    fn feet_follow_supported_land_across_the_join() {
        let planet = &PLANETS[0];
        let size = ae::Vec2::new(planet.ring, 1024.0);
        let floor = ae::Block::solid(
            "floor",
            ae::Vec2::new(0.0, 960.0),
            ae::Vec2::new(size.x, 64.0),
        );
        let room = |blocks| {
            let mut room = RoomSpec::new(
                "frontier_road",
                ae::World::new("frontier_road", size, size * 0.5, blocks),
            );
            room.metadata.map_origin = Some([0, 0]);
            room
        };
        let flat = room(vec![floor.clone()]);
        let ring = Ring::of(planet, std::iter::once(&flat)).unwrap();
        assert_eq!(ring.profile(64), vec![0.0; 64]);
        let mut land = room(vec![
            floor,
            ae::Block::solid(
                "mesa",
                ae::Vec2::new(0.0, 864.0),
                ae::Vec2::new(1024.0, 96.0),
            ),
            ae::Block::solid(
                "platform",
                ae::Vec2::new(0.0, 500.0),
                ae::Vec2::new(1024.0, 32.0),
            ),
        ]);
        land.props.push(PropSpec {
            id: "tree".into(),
            name: "tree".into(),
            kind: "tree".into(),
            pos: ae::Vec2::new(512.0, 800.0),
            size: ae::Vec2::new(64.0, 128.0),
            rotation_radians: 0.0,
            flip_x: false,
            flip_y: false,
            draw: Default::default(),
            draw_order: None,
            scenery_depth: None,
            present_when: None,
        });
        let ring = Ring::of(planet, std::iter::once(&land)).unwrap();
        let mut sky = flat;
        picture(&ring, 0.0, &mut sky);
        let tree = &sky.props[0];
        let mut profiles = Profiles::default();
        profiles.heights[0] = ring.profile(64);
        assert_eq!(profiles.at(0, planet.home_x() - 128.0), 32.0);
        for x in [tree.pos.x, tree.pos.x + planet.ring] {
            let elevation = profiles.at(0, x);
            assert_eq!(elevation, 96.0);
            assert_eq!(GROUND_Y - tree.pos.y - tree.size.y * 0.5 + elevation, 96.0);
        }
    }
}
