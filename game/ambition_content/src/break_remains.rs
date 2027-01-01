//! Make the pieces of a broken prop in the order of their rooms and names.

use ambition_content_schemas::break_remains::{Packing, Remains, SCHEMA};
use ambition_entity_catalog::placements::{BreakableSpec, LooseSpec};
use ambition_entity_catalog::prop_appearance::{PropAppearance, PropDraw};
use ambition_platformer2d::breakables::{BreakableFeature, creation::{create_breakables, RuntimeBreakable}};
use ambition_platformer2d::combat::components::FeatureName;
use ambition_platformer2d::world::rooms::live_room_definition_in;
use ambition_platformer2d_core::{self as ae, replay_messages::ReplayMessageReader};
use ambition_platformer2d_shared_tangle::{
    frame_env::{FrameEnv, ResolvedMotionFrame}, lifecycle::{BrokenCommitted, ObjectIndex, SessionScopeId, InRoomInstance},
    schedule::{BreakSlot, GameplayGated, SimScheduleExt},
};
use bevy::prelude::*;

#[derive(Resource, Default)]
struct Contents(Remains);

pub(crate) fn publish(world: &mut World, pack: &ambition_content_pack::PreparedContentPack) {
    let rows = pack.lowered::<Remains>(&ambition_content_pack::SchemaId::new(SCHEMA));
    world.insert_resource(Contents(rows.cloned().unwrap_or_default()));
}

pub(crate) fn install(app: &mut App) {
    let pack = crate::pack::select(app.world_mut());
    publish(app.world_mut(), &pack);
    let sim = app.sim_schedule();
    app.add_systems(sim, leave_pieces.in_set(GameplayGated).after(BreakSlot)
        .run_if(ambition_platformer2d_core::a_message_waits::<BrokenCommitted>));
}

struct Child {
    row: RuntimeBreakable,
    velocity: Option<Vec2>,
}

fn unpack(name: &str, at: Vec2, art: &PropAppearance, pack: &Packing, down: Vec2, blow: Vec2) -> Vec<Child> {
    let frame = Vec2::from(pack.frame);
    let scale = Vec2::from_array(art.size) / frame;
    let mirror = Vec2::new(if art.flip_x { -1.0 } else { 1.0 }, if art.flip_y { -1.0 } else { 1.0 });
    let center = at + Vec2::from_array(art.center_offset);
    let turn = Vec2::from_angle(art.turn);
    let place = |point| center + turn.rotate((Vec2::from(point) - frame * 0.5) * scale * mirror);
    let tray = pack.pieces.iter().map(|p| place(p.at)).sum::<Vec2>() / pack.pieces.len() as f32;
    pack.pieces.iter().enumerate().map(|(index, piece)| {
        let pos = place(piece.at);
        let size = scale * piece.size;
        let key = format!("{name}.{index}");
        let mut spec = BreakableSpec::new(1);
        spec.appearance = Some(PropAppearance {
            look: piece.look.clone(), size: size.to_array(), center_offset: [0.0; 2],
            turn: art.turn + piece.turn * mirror.x * mirror.y,
            flip_x: art.flip_x, flip_y: art.flip_y, draw: PropDraw::Structure, order: index as u32,
        });
        spec.loose = Some(LooseSpec { mass: 0.2, bounce: 0.25, gravity: 1.0, hung: false, manual_release: false });
        Child {
            row: RuntimeBreakable { key: key.clone(), label: key,
                aabb: ae::Aabb::new(pos, size * 0.5), spec, initialization: () },
            velocity: Some((pos - tray).normalize_or_zero() * pack.throw.out
                - down * pack.throw.up + blow * pack.throw.blow),
        }
    }).collect()
}

type Reads = bevy::ecs::system::SystemState<(
    ReplayMessageReader<'static, 'static, BrokenCommitted>, FrameEnv<'static, 'static>,
)>;

fn leave_pieces(world: &mut World, mut state: Local<Option<Reads>>) {
    let state = state.get_or_insert_with(|| Reads::new(world));
    let Ok((mut breaks, _)) = state.get_mut(world) else { return };
    let mut events: Vec<_> = breaks.read().cloned().collect();
    if events.is_empty() { return; }
    events.sort_by(|a, b| (a.room, &a.thing).cmp(&(b.room, &b.thing)));
    let objects = ObjectIndex::capture(world);
    let mut names = std::collections::BTreeSet::new();
    for (room, feature) in world.query::<(&InRoomInstance, &BreakableFeature)>().iter(world) {
        if let Some(key) = &feature.creation_key { names.insert((room.0, key.clone())); }
    }
    for fact in events {
        let Ok(entity) = objects.resolve(SessionScopeId(fact.object.session), fact.object) else { continue };
        let down = if let Some(frame) = world.get::<ResolvedMotionFrame>(entity) {
            frame.down()
        } else {
            // A static prop can break before its first motion step.
            let bounds = world.get::<ae::BodyKinematics>(entity).map_or_else(
                || ae::Aabb::new(fact.at, ae::Vec2::ZERO), |body| body.aabb());
            let Ok((_, env)) = state.get_mut(world) else { continue };
            env.reference_basis(bounds, Some(fact.room)).down
        };
        let Some(feature) = world.get::<BreakableFeature>(entity) else { continue };
        let name = feature.creation_key.as_deref().unwrap_or_else(||
            world.get::<FeatureName>(entity).map_or(fact.thing.as_str(), |label| label.0.as_str()));
        let Some(art) = feature.appearance() else { continue };
        let children = if let Some(pack) = world.resource::<Contents>().0.remains.get(&art.look) {
            unpack(name, fact.at, art, pack, down, feature.breaking_velocity())
        } else if name.starts_with("rock/") && live_room_definition_in(world, Some(fact.room))
            .is_some_and(|def| crate::sky::space_at(def.id()).is_some()) {
            crate::sky::rocks::remains(name, fact.at, feature).into_iter()
                .map(|row| Child { row, velocity: None }).collect()
        } else { continue };
        if children.is_empty() || children.iter().any(|child| names.contains(&(fact.room, child.row.key.clone()))) {
            continue;
        }
        let mut speeds = std::collections::BTreeMap::new();
        let rows: Vec<_> = children.into_iter().map(|child| {
            if let Some(speed) = child.velocity { speeds.insert(child.row.key.clone(), speed); }
            child.row
        }).collect();
        match create_breakables(world, entity, &rows, Default::default()) {
            Ok(made) => for child in made {
                if let Some(&speed) = speeds.get(&child.key) {
                    if let Some(mut body) = world.get_mut::<ae::BodyKinematics>(child.entity) {
                        ae::movement::propel_object(&mut body, speed);
                    }
                    if let Some(mut feature) = world.get_mut::<BreakableFeature>(child.entity) {
                        feature.spin_in_flight(speed.perp_dot(down) * 0.035);
                    }
                }
                names.insert((fact.room, child.key));
            },
            Err(why) => warn!("{} broke without its pieces: {why}", fact.thing),
        }
    }
}
