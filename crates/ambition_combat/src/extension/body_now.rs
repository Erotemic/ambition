//! Sample the same facts for every controller when a module asks for a body.
use ambition_characters::control::{ActorControl, DrivingParticipant};
use ambition_combat_port::{BodyNow, BodyPoint, BodyPort, PlayingMove, Verb};
use ambition_extension_host::ExtensionAppExt;
use ambition_extension_sdk::phases::*;
use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::{
    frame_env::ResolvedMotionFrame, lifecycle::InRoomInstance, sim_id::SimId,
};
use bevy::prelude::*;

pub(super) fn install(app: &mut App) {
    for phase in [
        ACTOR_THINK,
        TECHNIQUE_EXECUTION,
        WIELDED_USE,
        BODY_CONTACT,
        MODULE_ENTITY_TICK,
        BOSS_CONDUCT,
        HIT_REACTION,
    ] {
        app.install_extension_observation::<BodyPort>(phase, "ambition_combat", |world, scope| {
            Some(sample(world, scope))
        });
    }
}
fn sample(world: &World, scope: Entity) -> Option<BodyNow> {
    let kin = world.get::<ae::BodyKinematics>(scope)?;
    let room = world.get::<InRoomInstance>(scope);
    let size = ambition_platformer2d_world::collision::with_room_in_world(world, room, |r| {
        r.base().size.into()
    });
    let playing = world
        .get::<crate::moveset::MovePlayback>(scope)
        .filter(|p| !p.settled())
        .map(|p| PlayingMove {
            id: p.spec.id.clone(),
            occurrence: p.instance,
            aim: p.aimed_stick.map(Into::into),
        });
    let mut pressed = Vec::new();
    if let Some(control) = world.get::<ActorControl>(scope) {
        pressed.extend(
            Verb::ALL
                .iter()
                .copied()
                .filter(|verb| control.0.verbs.pressed(super::intent::body_verb(*verb))),
        );
    }
    Some(BodyNow {
        id: world.get::<SimId>(scope).map(|id| id.as_str().to_owned()),
        position: kin.pos.into(),
        velocity: kin.vel.into(),
        size: kin.size().into(),
        facing: kin.facing.signum(),
        down: world
            .get::<ResolvedMotionFrame>(scope)
            .map_or(ae::DEFAULT_GRAVITY_DIR, |frame| frame.down())
            .into(),
        on_ground: world
            .get::<ae::BodyGroundState>(scope)
            .is_some_and(|g| g.on_ground),
        tumbling: world
            .get::<ae::BodyMotionFacts>(scope)
            .is_some_and(|m| m.tumbling),
        driven: world.get::<DrivingParticipant>(scope).is_some(),
        in_play: world.get::<crate::death_rules::OutOfPlay>(scope).is_none(),
        pressed,
        r#move: playing,
        points: points(world, scope).unwrap_or_default(),
        room: size,
    })
}

pub(super) fn points(world: &World, scope: Entity) -> Option<Vec<BodyPoint>> {
    let rig = world.get::<crate::body_rig::BodyRig>(scope)?;
    let pose = world.get::<crate::body_rig::BodyRigPose>(scope)?;
    let feet = crate::body_rig::rig_feet_from_centre(
        world.get::<crate::body_rig::RigFeetOffset>(scope),
        world.get::<ae::BodyKinematics>(scope),
    );
    Some(
        pose.attachments_from_centre(&rig.0, feet)?
            .map(|(name, at)| BodyPoint {
                name: name.to_owned(),
                at: at.into(),
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_room_has_no_body_and_an_airborne_body_has_no_ground() {
        let mut world = World::new();
        let room = world.spawn_empty().id();
        assert!(sample(&world, room).is_none());
        let body = world.spawn(ae::BodyKinematics::default()).id();
        assert!(!sample(&world, body).unwrap().on_ground);
        world.entity_mut(body).insert(ae::BodyGroundState {
            on_ground: true,
            ..Default::default()
        });
        assert!(sample(&world, body).unwrap().on_ground);
    }
    /// A body reads its presses' edges, whether it tumbles, and its room's size.
    #[test]
    fn a_body_reads_its_presses_its_tumble_and_its_room() {
        use ambition_platformer2d_core as ae;
        let mut world = World::new();
        ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(
            &mut world,
            ae::RoomGeometry(ae::World::new(
                "stage",
                ae::Vec2::new(640.0, 480.0),
                ae::Vec2::ZERO,
                Vec::new(),
            )),
        );
        let mut control = ActorControl::default();
        control.0.set_burst_pressed(true);
        let facts = ae::BodyMotionFacts {
            tumbling: true,
            ..Default::default()
        };
        let body = world
            .spawn((control, facts, ae::BodyKinematics::default()))
            .id();
        let observed = sample(&world, body).unwrap();
        assert_eq!(observed.pressed, [Verb::Burst]);
        assert!(observed.tumbling);
        assert_eq!(observed.room, Some([640.0, 480.0]));
        let mut jumped = ActorControl::default();
        jumped.0.set_jump_pressed(true);
        let jumper = world.spawn((jumped, ae::BodyKinematics::default())).id();
        assert_eq!(sample(&world, jumper).unwrap().pressed, [Verb::Jump]);
    }
}
