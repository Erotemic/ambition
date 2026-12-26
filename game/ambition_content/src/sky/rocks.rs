//! The rocks of the fields: one blow breaks a rock, and a large one comes
//! apart into two smaller ones. They are the breakables that every room can
//! have, so a blade, a shot and a bomb each work on them, and the pieces that
//! a break leaves are made while the room is live. The field is whole again
//! at the next visit.

use ambition_entity_catalog::placements::{
    BreakableCollisionSpec, BreakableSpec, HazardRespawn, PlacementSchema,
};
use ambition_entity_catalog::prop_appearance::{PropAppearance, PropDraw};
use ambition_platformer2d::breakables::creation::{create_breakables, RuntimeBreakable};
use ambition_platformer2d::breakables::BreakableFeature;
use ambition_platformer2d::combat::components::{CenteredAabb, FeatureName};
use ambition_platformer2d::world::placements::PlacementRecord;
use ambition_platformer2d::world::rooms::LiveRoomDefinition;
use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance};
use bevy::prelude::*;

use super::chart::{chart, Rock};
use super::space_at;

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

/// Each broken rock of a live space leaves its pieces, once: a rock whose
/// pieces are there has left them.
fn leave_the_pieces(world: &mut World, mut state: Local<Option<bevy::ecs::system::SystemState<Reads>>>) {
    let state = state.get_or_insert_with(|| bevy::ecs::system::SystemState::new(world));
    let Ok((rooms, rocks)) = state.get(world) else { return };
    let spaces: Vec<LiveRoomInstance> =
        rooms.iter().filter(|(_, definition)| space_at(definition.id()).is_some()).map(|(room, _)| *room).collect();
    let mut broken: Vec<(LiveRoomInstance, Entity, Rock)> = Vec::new();
    // Two live spaces have the same names.
    let mut names = std::collections::BTreeSet::new();
    for (entity, room, name, aabb, feature) in &rocks {
        let Some(id) = name.0.strip_prefix(NAME).filter(|_| spaces.contains(&room.0)) else { continue };
        names.insert((room.0, id.to_string()));
        let Some(appearance) = feature.appearance().filter(|_| feature.broken()) else { continue };
        let Some((shape, _)) = chart().shapes.iter().find(|(_, shape)| shape.art == appearance.look) else { continue };
        broken.push((
            room.0,
            entity,
            Rock {
                id: id.to_string(),
                at: aabb.center,
                width: appearance.size[0],
                shape: shape.clone(),
                flip: appearance.flip_x,
            },
        ));
    }
    // In the order of their rooms and names, so that every peer makes the same pieces.
    broken.sort_by(|a, b| (a.0, &a.2.id).cmp(&(b.0, &b.2.id)));
    for (space, entity, rock) in broken {
        let pieces: Vec<_> = pieces(&rock)
            .into_iter()
            .filter(|piece| !names.contains(&(space, piece.id.clone())))
            .map(|piece| {
                let name = format!("{NAME}{}", piece.id);
                RuntimeBreakable { key: name.clone(), label: name, aabb: body_of(&piece), spec: BreakableSpec { respawn: HazardRespawn::Never, ..spec_of(&piece) }, initialization: () }
            })
            .collect();
        if pieces.is_empty() {
            continue;
        }
        if let Err(refusal) = create_breakables(world, entity, &pieces, Default::default()) {
            warn_once!("the rock `{}` leaves no pieces: {refusal}", rock.id);
        }
    }
}

type Reads = (
    Query<'static, 'static, (&'static LiveRoomInstance, &'static LiveRoomDefinition)>,
    Query<
        'static,
        'static,
        (
            Entity,
            &'static InRoomInstance,
            &'static FeatureName,
            &'static CenteredAabb,
            &'static BreakableFeature,
        ),
    >,
);

/// Run condition: a space is live.
fn space_is_live(rooms: Query<&LiveRoomDefinition>) -> bool {
    rooms.iter().any(|definition| space_at(definition.id()).is_some())
}

pub(crate) fn install(app: &mut App) {
    use ambition_platformer2d_shared_tangle::schedule::{BreakSlot, GameplayGated, SimScheduleExt};
    let sim = app.sim_schedule();
    app.add_systems(sim, leave_the_pieces.in_set(GameplayGated).after(BreakSlot).run_if(space_is_live));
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
