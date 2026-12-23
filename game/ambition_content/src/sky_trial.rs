//! The sky trial: one stretch of the Western road under a sky that goes on
//! into space, to feel the crossing before anything is built on it
//! (`docs/planning/engine/continuous-space-travel-spike.md`, the first
//! slice). Start in it with `--start-room sky_trial/western`; no door leads
//! here.
//!
//! The simulation is one flat room: across is a place on the ring of the
//! planet, up is height above it. Only the picture bends ([`Bend`]). So no
//! room is crossed on the way up, no gravity tilts, and the place a body
//! comes down on is the place under it.

use ambition_platformer2d::world::rooms::{
    CameraClampMode, CameraComposition, CameraRegionSelection, CameraZoneSpec, PropSpec, ResolvedRoom, RoomSet,
    RoomSource, RoomSpec, SceneryCardSpec,
};
use ambition_platformer2d_core::{self as ae, AabbExt as _};

/// The address prefix of the trial.
pub const DOMAIN: &str = "sky_trial/";
/// The one room of the trial.
pub const WESTERN: &str = "sky_trial/western";

/// The rooms of the Western road that the ring is made of, west to east.
const STRETCHES: [&str; 2] = ["frontier_belt_sage_basin", "frontier_belt_red_mesa"];
const STRETCH_WIDTH: f32 = 4096.0;
/// How far it is round the planet.
pub const RING: f32 = STRETCH_WIDTH * STRETCHES.len() as f32;
/// The radius of the planet when the picture is a full circle: the ground is
/// drawn at its true length, so nothing is made smaller.
pub const RADIUS: f32 = RING / std::f32::consts::TAU;
/// The room holds this many turns of the ring, side by side. The body starts
/// in the middle one. A shipped world joins its ends instead.
const TURNS: usize = 5;
/// The room above the road, and the planet's body under it.
const SKY: f32 = 7000.0;
/// The trial ends here, while the planet is still in view.
const CEILING: f32 = 5000.0;
const DEEP: f32 = 2600.0;
/// The road's ground in a stretch, from the top of that stretch.
const ROAD_FLOOR: f32 = 1408.0;
/// The road's ground in the trial room.
pub const GROUND_Y: f32 = SKY + ROAD_FLOOR;
/// The left edge of the turn that holds the props, and that the body starts in.
pub const HOME_X: f32 = RING * (TURNS / 2) as f32;

/// The heights the crossing is made of, in px above the ground.
pub mod height {
    /// The ground begins to bend, and is a full circle.
    pub const BEND: [f32; 2] = [800.0, 2600.0];
    /// The road's own framing lets go, from whole to none.
    pub const ROAD_VIEW: [f32; 2] = [350.0, 2600.0];
    /// The framing near the planet lets go for the one of far space.
    pub const NEAR_VIEW: [f32; 2] = [2600.0, 4500.0];
    /// The day thins to dark.
    pub const DARK: [f32; 2] = [700.0, 2300.0];
    /// The stars come out.
    pub const STARS: [f32; 2] = [1200.0, 2600.0];
}

/// A view of space: how much of the world it shows, on the view's own scale,
/// and how far it looks from the body toward the planet.
struct SpaceView {
    zoom: f32,
    lean: f32,
}
const NEAR_SPACE: SpaceView = SpaceView { zoom: 11.0, lean: 1500.0 };
const FAR_SPACE: SpaceView = SpaceView { zoom: 24.0, lean: 3400.0 };

pub fn smoothstep([lo, hi]: [f32; 2], x: f32) -> f32 {
    let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The picture of the ground from one place over it: flat on the road, and
/// round the planet in space, with every curve between.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bend {
    /// The place on the ring under the body, in room x: the top of the curve.
    pub anchor: f32,
    /// One over the radius the ground is drawn at: 0 is flat.
    pub curvature: f32,
}

impl Bend {
    /// The picture for a body at room x `anchor`, `height` above the ground.
    pub fn at(anchor: f32, height: f32) -> Self {
        Self { anchor, curvature: smoothstep(height::BEND, height) / RADIUS }
    }

    /// Where the place `height` above the ground at room x `x` is drawn, in
    /// px right of and above the ground under the body.
    pub fn place(&self, x: f32, height: f32) -> [f32; 2] {
        let across = x - self.anchor;
        let angle = across * self.curvature;
        // The flat ground is the limit; near it the radius is past the
        // precision of an f32, so the short series is used.
        if self.curvature * RADIUS < 1.0e-3 {
            return [across, height - across * angle * 0.5];
        }
        let radius = 1.0 / self.curvature;
        // `1 - cos` as a square keeps its digits at a small angle.
        let half = (angle * 0.5).sin();
        [(radius + height) * angle.sin(), height * angle.cos() - 2.0 * radius * half * half]
    }
}

/// The turn of the ring that brings a thing at `x` nearest to `anchor`, in px
/// to add to `x`.
pub fn nearest_turn(x: f32, anchor: f32) -> f32 {
    ((anchor - x) / RING).round() * RING
}

/// The trial's room source.
pub struct SkyTrial;

/// The digest of this file, which is all that [`SkyTrial`] resolves with.
pub const IMPLEMENTATION: u64 =
    ambition_platformer2d::world::rooms::implementation_digest(&[include_bytes!("sky_trial.rs")]);

impl RoomSource for SkyTrial {
    fn domain(&self) -> &str {
        DOMAIN
    }

    fn identity(&self) -> String {
        format!("sky_trial v1; implementation {IMPLEMENTATION:016x}")
    }

    fn resolve(&self, address: &str, world: &RoomSet) -> Result<ResolvedRoom, String> {
        if address != WESTERN {
            return Err(format!("`{address}` is not a room of the sky trial"));
        }
        let mut stretches = Vec::new();
        for id in STRETCHES {
            let definition =
                world.definition_by_id(id).ok_or_else(|| format!("the sky trial's stretch `{id}` is not authored"))?;
            stretches.push(definition.spec().clone());
        }
        Ok(ResolvedRoom { spec: western(&stretches), exits: Vec::new() })
    }
}

fn western(stretches: &[RoomSpec]) -> RoomSpec {
    let mut blocks = Vec::new();
    let mut props: Vec<PropSpec> = Vec::new();
    let mut scenery: Vec<SceneryCardSpec> = Vec::new();
    for turn in 0..TURNS {
        for (index, stretch) in stretches.iter().enumerate() {
            let offset = ae::Vec2::new(RING * turn as f32 + STRETCH_WIDTH * index as f32, SKY);
            let place = format!("{turn}_{index}");
            for (nth, block) in stretch.world.blocks.iter().enumerate() {
                // The ground is one block, laid below.
                if block.aabb.min.y >= ROAD_FLOOR {
                    continue;
                }
                let mut block = block.clone();
                block.id = Default::default();
                block.name = format!("{place}_{nth}");
                block.aabb = ae::aabb_from_min_size(ae::Vec2::from(block.aabb.min) + offset, block.aabb.half_size() * 2.0);
                blocks.push(block.with_art_color([0.0; 4]));
            }
            // The coach roofs do not move, so they are plain one-way ground.
            for roof in &stretch.moving_platforms {
                let min = roof.pos - roof.size * 0.5;
                blocks.push(
                    ae::Block::one_way(format!("{place}_{}", roof.id), min + offset, roof.size).with_art_color([0.0; 4]),
                );
            }
            // The picture of the ring comes from one turn of it.
            if turn == TURNS / 2 {
                props.extend(stretch.props.iter().cloned().map(|mut prop| {
                    prop.id = format!("{place}_{}", prop.id);
                    prop.pos += offset;
                    prop
                }));
                // A stretch repeats its far country past its own ends, for a
                // room with nothing beside it. On the ring the next stretch
                // is there.
                let own = |card: &&SceneryCardSpec| (0.0..STRETCH_WIDTH).contains(&(card.min.x + card.size.x * 0.5));
                scenery.extend(stretch.scenery.iter().filter(own).cloned().map(|mut card| {
                    card.id = format!("{place}_{}", card.id);
                    card.min += offset;
                    card
                }));
            }
        }
    }
    let size = ae::Vec2::new(RING * TURNS as f32, GROUND_Y + DEEP);
    // The ground goes on past the room, so no end of it is ever reached.
    blocks.push(
        ae::Block::solid("ground", ae::Vec2::new(-size.x, GROUND_Y), ae::Vec2::new(size.x * 3.0, DEEP))
            .with_art_color([0.0; 4]),
    );
    blocks.push(
        ae::Block::solid("ceiling", ae::Vec2::new(-size.x, GROUND_Y - CEILING - 200.0), ae::Vec2::new(size.x * 3.0, 200.0))
            .with_art_color([0.0; 4]),
    );
    let spawn = ae::Vec2::new(HOME_X + 1640.0, GROUND_Y - 24.0);
    let mut spec = RoomSpec::new(WESTERN, ae::World::new(WESTERN, size, spawn, blocks));
    spec.metadata = stretches[0].metadata.clone();
    spec.metadata.title = Some("The sky trial: the Western road".to_string());
    spec.props = props;
    spec.scenery = scenery;
    spec.camera_zones = camera_zones(size);
    spec
}

/// The road's own view near the ground, a view of the planet above it and a
/// wider one far out. They mix with the height, so the view pulls back all
/// the way up and never steps.
fn camera_zones(size: ae::Vec2) -> Vec<CameraZoneSpec> {
    let past = size.x;
    // From `top` (in height above the ground) down, over all of the room's
    // width and past its ends.
    let zone = |id: &str, top: f32, priority: i32, zoom: f32, lean: f32| CameraZoneSpec {
        composition: CameraComposition { zoom_hz: Some(10.0), ..Default::default() },
        id: id.to_string(),
        name: id.to_string(),
        aabb: ae::aabb_from_min_size(
            ae::Vec2::new(-past, GROUND_Y - top),
            ae::Vec2::new(size.x + past * 2.0, top + DEEP),
        ),
        priority,
        zoom: Some(zoom),
        target_offset: ae::Vec2::new(0.0, lean),
        easing_hz: Some(12.0),
        cinematic_lock: false,
        clamp_mode: CameraClampMode::None,
        scroll_policy: Default::default(),
    };
    let blend = |zone: &mut CameraZoneSpec, [low, high]: [f32; 2]| {
        zone.composition.selection = CameraRegionSelection::BlendY;
        zone.composition.blend_width = high - low;
    };
    let far = zone("sky_trial_far", past, 0, FAR_SPACE.zoom, FAR_SPACE.lean);
    let mut near = zone("sky_trial_near", height::NEAR_VIEW[1], 1, NEAR_SPACE.zoom, NEAR_SPACE.lean);
    blend(&mut near, height::NEAR_VIEW);
    let mut road = zone("sky_trial_road", height::ROAD_VIEW[1], 2, 2.0, 0.0);
    blend(&mut road, height::ROAD_VIEW);
    road.clamp_mode = CameraClampMode::ZoneBounds;
    road.composition.bounds = Some(ae::aabb_from_min_size(
        ae::Vec2::splat(-past),
        ae::Vec2::new(size.x + past * 2.0, past + GROUND_Y + 128.0),
    ));
    vec![far, near, road]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// On the road the picture is the room: no place moves by a pixel.
    #[test]
    fn the_ground_is_drawn_flat_from_the_road() {
        let bend = Bend::at(5000.0, height::BEND[0]);
        for (x, up) in [(5000.0, 0.0), (9000.0, 0.0), (1200.0, 700.0)] {
            assert_eq!(bend.place(x, up), [x - 5000.0, up]);
        }
    }

    /// In space the two ways round meet at the far side: a closed circle.
    #[test]
    fn the_ring_closes_in_space() {
        let bend = Bend::at(5000.0, height::BEND[1]);
        let [east, west] = [0.5, -0.5].map(|turn| bend.place(5000.0 + RING * turn, 0.0));
        assert!((east[0] - west[0]).abs() < 1.0 && (east[1] - west[1]).abs() < 1.0, "{east:?} {west:?}");
        assert!((east[1] + 2.0 * RADIUS).abs() < 1.0, "the far side is not a diameter away: {east:?}");
    }

    /// The picture has no jump on the way up: a step of one px of height
    /// moves no place in the view by more than a few px. This covers the
    /// change of formula near the flat ground.
    #[test]
    fn no_place_jumps_as_the_body_climbs() {
        let mut last: Option<Vec<[f32; 2]>> = None;
        for height in 850..2900 {
            let bend = Bend::at(5000.0, height as f32);
            let places: Vec<_> =
                (-8..=8).flat_map(|n| [0.0, 700.0].map(|up| bend.place(5000.0 + n as f32 * 500.0, up))).collect();
            if let Some(last) = last.replace(places.clone()) {
                for (a, b) in last.iter().zip(&places) {
                    let moved = (a[0] - b[0]).hypot(a[1] - b[1]);
                    assert!(moved < 8.0, "a place moves {moved} px at height {height}: {a:?} to {b:?}");
                }
            }
        }
    }

    /// The body is over the same place of the ground at every height.
    #[test]
    fn the_place_under_the_body_is_the_place_it_lands_on() {
        for height in [0.0, 1000.0, 1900.0, 5000.0] {
            assert_eq!(Bend::at(7321.0, height).place(7321.0, 0.0), [0.0, 0.0]);
        }
    }
}
