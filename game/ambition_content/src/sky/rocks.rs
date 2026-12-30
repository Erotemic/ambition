//! The rocks of the fields: one blow breaks a rock, and a large one comes
//! apart into two smaller ones. They are the breakables that every room can
//! have, so a blade, a shot and a bomb each work on them, and the pieces that
//! a break leaves are made while the room is live. The field is whole again
//! at the next visit.

use ambition_entity_catalog::placements::{
    BreakableCollisionSpec, BreakableSpec, HazardRespawn, PlacementSchema,
};
use ambition_entity_catalog::prop_appearance::{PropAppearance, PropDraw};
use ambition_platformer2d::breakables::creation::RuntimeBreakable;
use ambition_platformer2d::breakables::BreakableFeature;
use ambition_platformer2d::world::placements::PlacementRecord;
use ambition_platformer2d_core as ae;

use super::chart::{chart, Rock};

/// What the name of a rock starts with.
const NAME: &str = "rock/";
/// How much of a rock's picture its body fills: the corners are clear.
const BODY: f32 = 0.78;
/// A rock narrower than this leaves nothing when it breaks.
const SPLITS: f32 = 220.0;
/// How wide each of the two pieces is by the rock they come from.
const PIECE: f32 = 0.56;

fn art_of(shape: &str) -> &'static super::chart::Shape {
    &chart().shapes[shape]
}

fn body_of(rock: &Rock) -> ae::Aabb {
    let size = ae::Vec2::new(rock.width, rock.width * art_of(&rock.shape).tall);
    ae::Aabb::new(rock.at, size * BODY * 0.5)
}

fn spec_of(rock: &Rock) -> BreakableSpec {
    let shape = art_of(&rock.shape);
    let mut spec = BreakableSpec::new(1);
    spec.collision = BreakableCollisionSpec::Solid;
    spec.respawn = HazardRespawn::OnRoomReload;
    spec.appearance = Some(PropAppearance {
        look: shape.art.clone(),
        turn: 0.0,
        size: [rock.width, rock.width * shape.tall],
        center_offset: [0.0; 2],
        flip_x: rock.flip,
        flip_y: false,
        draw: PropDraw::Structure,
        order: 0,
    });
    spec
}

/// The placement of a rock of the chart.
pub fn placement(rock: &Rock) -> PlacementRecord {
    let name = format!("{NAME}{}", rock.id);
    PlacementRecord {
        id: ae::PlacementId::new(name.clone()),
        name,
        schema: PlacementSchema::Breakable(spec_of(rock)),
        aabb: body_of(rock),
        present_when: None,
        arrives_in: Default::default(),
        starts: Default::default(),
    }
}

/// The two pieces that `rock` comes apart into, or none.
pub fn pieces(rock: &Rock) -> Vec<Rock> {
    if rock.width < SPLITS {
        return Vec::new();
    }
    // Which way it comes apart is the rock's own.
    let turn = ambition_platformer2d::world::rooms::implementation_digest(&[rock.id.as_bytes()]) % 628;
    let way = ae::Vec2::from_angle(turn as f32 / 100.0);
    let names: Vec<&String> = chart().shapes.keys().collect();
    [1.0f32, -1.0]
        .into_iter()
        .enumerate()
        .map(|(nth, side)| Rock {
            id: format!("{}.{nth}", rock.id),
            at: rock.at + way * side * rock.width * 0.34,
            width: rock.width * PIECE,
            shape: names[(turn as usize + nth) % names.len()].clone(),
            flip: side < 0.0,
        })
        .collect()
}

/// Use the chart for the shape and size of the next rocks.
pub(crate) fn remains(name: &str, at: ae::Vec2, feature: &BreakableFeature) -> Vec<RuntimeBreakable> {
    let Some(id) = name.strip_prefix(NAME) else { return vec![] };
    let Some(appearance) = feature.appearance() else { return vec![] };
    let Some((shape, _)) = chart().shapes.iter().find(|(_, shape)| shape.art == appearance.look)
        else { return vec![] };
    let rock = Rock {
        id: id.into(), at, width: appearance.size[0], shape: shape.clone(), flip: appearance.flip_x,
    };
    pieces(&rock).into_iter().map(|piece| {
        let name = format!("{NAME}{}", piece.id);
        RuntimeBreakable {
            key: name.clone(), label: name, aabb: body_of(&piece),
            spec: BreakableSpec { respawn: HazardRespawn::Never, ..spec_of(&piece) }, initialization: (),
        }
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A large rock comes apart, its pieces come apart, and it ends.
    #[test]
    fn a_rock_comes_apart_until_nothing_is_left() {
        let whole = Rock { id: "a/1_1_0".into(), at: ae::Vec2::ZERO, width: 700.0, shape: "round".into(), flip: false };
        let (mut standing, mut blows) = (vec![whole], 0);
        while let Some(rock) = standing.pop() {
            blows += 1;
            let left = pieces(&rock);
            for piece in &left {
                assert!(piece.width < rock.width && piece.at.distance(rock.at) < rock.width * 0.5, "{piece:?}");
            }
            standing.extend(left);
        }
        assert_eq!(blows, 7);
    }
}
