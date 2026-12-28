//! What the passages through doors and gates look like this tick
//! (`rooms::passage`): presentation reads these, never the passage.
//!
//! - A body in a passage draws the row its passage names, at the size, opacity
//!   and shade its passage gives ([`PassageLookView`] beside its
//!   `BodyPoseView`).
//! - A door opens and shuts with the passage through it, and a gate ripples
//!   ([`PassageViews`]).

use bevy::prelude::*;

#[cfg(feature = "simulation")]
use ambition_platformer2d_session::rooms::passage::{PassagePose, ZonePassage};
#[cfg(feature = "simulation")]
use ambition_sprite_sheet::character::CharacterAnim;

use ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance;
#[cfg(feature = "simulation")]
use ambition_platformer2d_shared_tangle::lifecycle::LiveRooms;

#[cfg(feature = "simulation")]
use crate::{pose_view::BodyPoseHistory, ActorAnimIndex};

/// How a body in a passage is drawn: about its feet, `scale` of its size,
/// `alpha` of it showing, `shade` of the way to black, `transit` of the way
/// into a gate's light (a cue the body overlay may draw).
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct PassageLookView {
    pub scale: f32,
    pub alpha: f32,
    pub shade: f32,
    pub transit: f32,
}

impl PassageLookView {
    /// A body that is in the world and not drawn: inside a vehicle, or the
    /// voice of a platform.
    pub const UNSEEN: Self = Self { scale: 1.0, alpha: 0.0, shade: 0.0, transit: 0.0 };
}

/// The doors and gates passages are going through this tick.
///
/// Each by its live room and zone id: a zone id is unique in its room only
/// (seven sandbox rooms author a `return_door`), and two rooms can be live.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct PassageViews {
    /// A door's room and zone, and how open it is (0 shut, 1 open).
    pub doors: Vec<(Option<LiveRoomInstance>, String, f32)>,
    /// Each body that a gate takes in or gives out.
    pub gates: Vec<GateRipple>,
}

/// One body that goes through a gate.
#[derive(Clone, Debug, PartialEq)]
pub struct GateRipple {
    pub room: Option<LiveRoomInstance>,
    pub zone: String,
    /// The ripple row the gate plays: `swallow` or `emit`.
    pub row: &'static str,
    /// How far through the row it is, 0 to 1.
    pub progress: f32,
    /// The body: two that follow each other with no gap are two ripples.
    pub body: Entity,
}

impl PassageViews {
    /// How open the door of `zone` in live room `room` is, when a passage
    /// goes through it.
    pub fn door_open(&self, room: Option<LiveRoomInstance>, zone: &str) -> Option<f32> {
        self.doors
            .iter()
            .filter(|(at, id, _)| *at == room && id == zone)
            .map(|(.., open)| *open)
            .reduce(f32::max)
    }

    /// The ripple the gate of `zone` in live room `room` plays, when a
    /// passage goes through it.
    pub fn gate_ripple(&self, room: Option<LiveRoomInstance>, zone: &str) -> Option<(&'static str, f32)> {
        self.gates
            .iter()
            .find(|ripple| ripple.room == room && ripple.zone == zone)
            .map(|ripple| (ripple.row, ripple.progress))
    }
}

#[cfg(feature = "simulation")]
pub(crate) fn row_of(pose: PassagePose) -> (&'static [&'static str], CharacterAnim) {
    // A body with no back view walks through. It does not climb.
    match pose {
        PassagePose::TurnAway => (&["turn_away", "idle_back", "walk"], CharacterAnim::LadderClimb),
        PassagePose::WalkAway => (&["walk_away", "idle_back", "walk"], CharacterAnim::LadderClimb),
        PassagePose::BackTo => (&["idle_back", "climb"], CharacterAnim::LadderClimb),
        PassagePose::Walk => (&["walk"], CharacterAnim::Walk),
        PassagePose::Jump => (&["jump"], CharacterAnim::Jump),
        PassagePose::Fall => (&["fall"], CharacterAnim::Fall),
    }
}

/// Set the passage pose after the body and actor animation states advance.
#[cfg(feature = "simulation")]
pub(crate) fn rebuild_passage_views(
    mut commands: Commands,
    mut views: ResMut<PassageViews>,
    mut actors: Option<ResMut<ActorAnimIndex>>,
    mut bodies: Query<(
        Entity,
        &ZonePassage,
        Option<&mut BodyPoseHistory>,
        Option<&PassageLookView>,
    )>,
    stale: Query<Entity, (With<PassageLookView>, Without<ZonePassage>)>,
    // A rider inside its mount is not drawn.
    riders: Query<(Entity, &ambition_mount::RidingOn), Without<ZonePassage>>,
    enclosing: Query<&ambition_mount::MountSlot, With<ambition_mount::EnclosesRider>>,
    // The voice of a platform is not drawn: the platform is.
    voices: Query<Entity, (With<ambition_platformer2d_world::placements::VoiceOf>, Without<ZonePassage>)>,
    rooms: LiveRooms,
) {
    let mut next = PassageViews::default();
    for (entity, passage, pose, shown) in &mut bodies {
        // The door or gate is in the room the body is in: the room it leaves
        // while it goes in, the room it arrived in while it comes out.
        let room = rooms.of(entity);
        if let Some((zone, open)) = passage.door_open() {
            next.doors.push((room, zone.to_string(), open));
        }
        if let Some((zone, row, k)) = passage.gate_ripple() {
            next.gates.push(GateRipple { room, zone: zone.to_string(), row, progress: k, body: entity });
        }
        match passage.look() {
            Some(look) => {
                if let Some(mut pose) = pose {
                    pose.passage = Some(look.pose);
                }
                let view = PassageLookView { scale: look.scale, alpha: look.alpha, shade: look.shade, transit: look.transit };
                if let Some(actors) = actors.as_deref_mut() {
                    let (chain, anim) = row_of(look.pose);
                    actors.apply_passage(entity, anim, chain, view);
                }
                if shown != Some(&view) {
                    commands.entity(entity).try_insert(view);
                }
            }
            None => {
                if shown.is_some() {
                    commands.entity(entity).try_remove::<PassageLookView>();
                }
            }
        }
    }
    let inside: Vec<Entity> = riders
        .iter()
        .filter(|(rider, riding)| enclosing.get(riding.mount).is_ok_and(|slot| slot.rider == Some(*rider)))
        .map(|(rider, _)| rider)
        .chain(&voices)
        .collect();
    for rider in &inside {
        if let Some(actors) = actors.as_deref_mut() {
            actors.hide(*rider);
        }
        if !stale.contains(*rider) {
            commands.entity(*rider).try_insert(PassageLookView::UNSEEN);
        }
    }
    for entity in stale.iter().filter(|entity| !inside.contains(entity)) {
        commands.entity(entity).try_remove::<PassageLookView>();
    }
    if *views != next {
        *views = next;
    }
}

#[cfg(all(test, feature = "simulation"))]
mod tests {
    use super::*;
    use ambition_platformer2d_session::rooms::passage::{PassageKind, PassageStage};
    use ambition_platformer2d_core as ae;

    /// Review finding #9 (2026-10-19). Two live rooms each have a door
    /// `return_door`, and a body goes through the one in the first room:
    /// that door opens and the other does not. Measured before: the door was
    /// named by its zone id alone, so both opened. Poison: drop the room
    /// from the key.
    #[test]
    fn a_passage_opens_the_door_of_its_own_room_only() {
        use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;
        let mut app = App::new();
        app.init_resource::<PassageViews>();
        app.add_systems(Update, rebuild_passage_views);
        let (here, there) = (LiveRoomInstance::ACTIVATION, LiveRoomInstance::ACTIVATION.next());
        let passage = ZonePassage {
            kind: PassageKind::Door,
            stage: PassageStage::Entering,
            elapsed: 0.3,
            from: ae::Vec2::new(90.0, 177.0),
            zone: "return_door".into(),
            foot: ae::Vec2::new(100.0, 200.0),
            heart: ae::Vec2::new(100.0, 104.0),
            half_h: 23.0,
            facing: 1.0,
            crossing: None,
            recorded: false,
            recorded_at: 0.0,
            arrival: None,
            room: None,
        };
        app.world_mut().spawn((passage, InRoomInstance(here)));
        app.update();
        let views = app.world().resource::<PassageViews>();
        assert!(views.door_open(Some(here), "return_door").is_some_and(|open| open > 0.0), "premise: its door opens");
        assert_eq!(views.door_open(Some(there), "return_door"), None, "the door of the same name in the other room opened");
    }

    /// A passage changes the pose of its actor in one live room.
    #[test]
    fn a_body_on_the_actor_road_draws_its_passage() {
        use crate::anim_index::{advance_actor_anim_poses, rebuild_actor_anim_index, spawn_pose_fixture};
        use crate::pose_view::{advance_body_pose_history, rebuild_body_pose_views, BodyPoseView};
        use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance, PosedBody};

        let mut app = App::new();
        app.init_resource::<PassageViews>();
        app.init_resource::<ActorAnimIndex>();
        app.insert_resource(ambition_sprite_sheet::test_support::shared_sprites());
        app.add_systems(
            FixedUpdate,
            ((advance_actor_anim_poses, advance_body_pose_history), rebuild_passage_views).chain(),
        );
        app.add_systems(Update, (rebuild_actor_anim_index, rebuild_body_pose_views));
        let passage = ZonePassage {
            kind: PassageKind::Door,
            stage: PassageStage::Entering,
            elapsed: 0.01,
            from: ae::Vec2::new(90.0, 177.0),
            zone: "a door".into(),
            foot: ae::Vec2::new(100.0, 200.0),
            heart: ae::Vec2::new(100.0, 104.0),
            half_h: 23.0,
            facing: 1.0,
            crossing: None,
            recorded: false,
            recorded_at: 0.0,
            arrival: None,
            room: None,
        };
        let look = passage.look().expect("premise: the passage holds the body and has a look");
        let entry_room = LiveRoomInstance::ACTIVATION;
        let other_room = entry_room.next();
        let npc = spawn_pose_fixture(&mut app, "npc");
        app.world_mut().entity_mut(npc).insert((PosedBody, passage, InRoomInstance(entry_room)));
        let bystander = spawn_pose_fixture(&mut app, "npc");
        app.world_mut().entity_mut(bystander).insert(InRoomInstance(other_room));
        app.world_mut().run_schedule(FixedUpdate);
        app.world_mut().run_schedule(Update);

        let index = app.world().resource::<ActorAnimIndex>();
        assert_eq!(index.len(), 2);
        assert!(index.get("npc").is_none());
        let frame = index.get_in("npc", Some(entry_room)).expect("the npc's frame");
        assert_eq!(
            (frame.anim, frame.clip.as_ref().map(|clip| clip.clip()), frame.passage_look),
            (
                CharacterAnim::LadderClimb,
                Some("turn_away"),
                Some(PassageLookView { scale: look.scale, alpha: look.alpha, shade: look.shade, transit: look.transit })
            ),
            "the actor frame draws the passage's row and look"
        );
        let pose = app.world().get::<BodyPoseView>(npc).unwrap();
        assert_eq!(pose.anim, frame.anim);
        assert_eq!(pose.clip, frame.clip);
        let bystander = index.get_in("npc", Some(other_room)).expect("the bystander's frame");
        assert_eq!(
            (bystander.anim, bystander.clip.is_none(), bystander.passage_look),
            (CharacterAnim::Idle, true, None),
            "control: a body outside a passage keeps its frame"
        );

        app.world_mut().entity_mut(npc).remove::<ZonePassage>();
        app.world_mut().run_schedule(FixedUpdate);
        app.world_mut().run_schedule(Update);
        let frame = app.world().resource::<ActorAnimIndex>().get_in("npc", Some(entry_room)).unwrap();
        assert_eq!(frame.anim, CharacterAnim::Idle);
        assert!(frame.clip.is_none() && frame.passage_look.is_none());
        let pose = app.world().get::<BodyPoseView>(npc).unwrap();
        assert_eq!(pose.anim, CharacterAnim::Idle);
        assert!(pose.clip.is_none());

        app.world_mut().despawn(npc);
        app.world_mut().run_schedule(FixedUpdate);
        app.world_mut().run_schedule(Update);
        let index = app.world().resource::<ActorAnimIndex>();
        assert!(index.get_in("npc", Some(entry_room)).is_none());
        assert_eq!(index.get_in("npc", Some(other_room)).unwrap().anim, CharacterAnim::Idle);
    }
}
