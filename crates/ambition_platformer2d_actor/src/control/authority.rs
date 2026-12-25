//! Live participant-to-body driving authority.
//!
//! [`DrivingParticipant`] states who currently drives a body; [`Brain`] remains
//! AI policy and is not replaced during possession. This differs from prepared
//! match `ControlAuthority`, which specifies how a roster seat is initially
//! bound. This module reconciles runtime possession redirects only.

use ambition_characters::control::DrivingParticipant;
use bevy::prelude::*;

use crate::control::possession::PossessionState;

/// Redirect each possession seat and return it to its home on release.
/// Seats without an active home record keep their authored assignments.
pub fn project_driving_participant(
    mut commands: Commands,
    mut states: ResMut<PossessionState>,
    alive: Query<()>,
    held: Query<(Entity, &DrivingParticipant)>,
    replay: Option<Res<ambition_platformer2d_shared_tangle::lifecycle::RoomReplay>>,
    hidden: crate::control::possession::HiddenByRoomReplay,
) {
    let seat_of = |entity: Entity| held.get(entity).map(|(_, seat)| seat.0).ok();
    for (slot, state) in states.iter_mut() {
        let Some(home) = state.home else {
            continue;
        };
        // Another room's possession is not this replay's to project.
        if crate::control::possession::foreign_to_room_replay(replay.as_deref(), &hidden, state) {
            continue;
        }
        match state.possessed.filter(|target| alive.get(*target).is_ok()) {
            Some(target) => {
                if seat_of(home) == Some(slot) {
                    commands.entity(home).try_remove::<DrivingParticipant>();
                }
                if seat_of(target) != Some(slot) {
                    commands.entity(target).try_insert(DrivingParticipant(slot));
                }
            }
            None => {
                // Retract the released seat before its home can consume input.
                for (entity, seat) in &held {
                    if entity != home && seat.0 == slot {
                        commands.entity(entity).try_remove::<DrivingParticipant>();
                    }
                }
                if alive.get(home).is_ok() && seat_of(home) != Some(slot) {
                    commands.entity(home).try_insert(DrivingParticipant(slot));
                }
                state.home = None;
            }
        }
    }
}

/// Admit a seat's possession that another App's authority decided (HP5,
/// `docs/planning/engine/hosted-prediction-contract.md`): the seat's home
/// body `home` drives `possessed`, or itself when `possessed` is `None`.
///
/// The decision goes through this owner, with the effects a possession
/// committed here has: the seat's [`PossessionState`] record, the target's
/// possession claim (filed on a possession, dropped on a release), fresh
/// control edges on both bodies, then the driving projection, at once (a
/// sleeping guest runs no simulation to project it). The release's transit
/// of the home body to the target is not repeated: the home body's place is
/// the authority's. The bodies keep their native construction: a possessed
/// actor stays an actor. A seat's gesture state is left as it is. Returns
/// whether anything changed; an admission that already holds changes
/// nothing.
pub fn admit_possession(
    world: &mut World,
    slot: ambition_characters::control::PlayerSlot,
    home: Entity,
    possessed: Option<Entity>,
) -> bool {
    let record = *world.resource::<PossessionState>().get(slot);
    let driver = |world: &World, body: Entity| world.get::<DrivingParticipant>(body).map(|driver| driver.0);
    let holds = match possessed {
        Some(target) => {
            record.possessed == Some(target)
                && record.home == Some(home)
                && driver(world, target) == Some(slot)
                && driver(world, home) != Some(slot)
        }
        None => record.possessed.is_none() && record.home.is_none() && driver(world, home) == Some(slot),
    };
    if holds {
        return false;
    }
    {
        let mut states = world.resource_mut::<PossessionState>();
        let record = states.get_mut(slot);
        record.possessed = possessed;
        record.home = Some(home);
    }
    use ambition_platformer2d_shared_tangle::temporary_control::{ControlClaimant, drop_claim, file_claim};
    let home_id = world.get::<ambition_platformer2d_shared_tangle::sim_id::SimId>(home).cloned();
    let mut queue = bevy::ecs::world::CommandQueue::default();
    {
        let mut commands = Commands::new(&mut queue, world);
        if let Some(former) = record.possessed.filter(|former| Some(*former) != possessed) {
            commands.entity(former).try_insert(ambition_characters::control::ActorControl::default());
            drop_claim(&mut commands, former, ControlClaimant::Possession);
        }
        if let Some(target) = possessed.filter(|target| record.possessed != Some(*target)) {
            commands.entity(home).try_insert(ambition_characters::control::ActorControl::default());
            commands.entity(target).try_insert(ambition_characters::control::ActorControl::default());
            if let Some(home_id) = home_id {
                file_claim(&mut commands, target, ControlClaimant::Possession, home_id);
            }
        }
    }
    queue.apply(world);
    use bevy::ecs::system::RunSystemOnce as _;
    if let Err(error) = world.run_system_once(project_driving_participant) {
        bevy::log::error!("an admitted possession could not be projected: {error}");
    }
    true
}

/// Admit a seat's driven body that another App's authority assigned
/// outright, with no possession behind it (HP3/HP5): `body` drives as
/// `slot`, and no other body does. A seat with an active possession record
/// is the possession's to project ([`admit_possession`]); this leaves it.
/// Returns whether anything changed.
pub fn admit_driver(world: &mut World, slot: ambition_characters::control::PlayerSlot, body: Entity) -> bool {
    if world.resource::<PossessionState>().get(slot).home.is_some() {
        return false;
    }
    let others: Vec<Entity> = world
        .query::<(Entity, &DrivingParticipant)>()
        .iter(world)
        .filter(|(other, driver)| *other != body && driver.0 == slot)
        .map(|(other, _)| other)
        .collect();
    let already = others.is_empty() && world.get::<DrivingParticipant>(body).is_some_and(|driver| driver.0 == slot);
    if already {
        return false;
    }
    for other in others {
        world.entity_mut(other).remove::<DrivingParticipant>();
    }
    world.entity_mut(body).insert(DrivingParticipant(slot));
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::control::possession::PossessionState;
    use ambition_characters::brain::Brain;
    use ambition_characters::control::PlayerSlot;

    /// Run the reconcile once over a world and read back who drives what.
    fn reconcile(app: &mut App) {
        app.add_systems(Update, project_driving_participant);
        app.update();
    }

    fn driver(app: &App, body: Entity) -> Option<PlayerSlot> {
        app.world().get::<DrivingParticipant>(body).map(|d| d.0)
    }

    /// With nobody possessing anything, the authored seats stand.
    ///
    /// the reconcile may not have an opinion about a body no possession
    /// touched: a seated versus fighter and an adventure session's home avatar
    /// can both hold the primary seat in one world today, and a system that
    /// recomputed the population would unseat one of them.
    #[test]
    fn outside_a_possession_the_authored_seat_is_left_exactly_as_spawned() {
        let mut app = App::new();
        app.init_resource::<PossessionState>();
        let home = app
            .world_mut()
            .spawn(DrivingParticipant(PlayerSlot::PRIMARY))
            .id();
        let cpu = app.world_mut().spawn(Brain::stand_still()).id();
        reconcile(&mut app);

        assert_eq!(driver(&app, home), Some(PlayerSlot::PRIMARY));
        assert_eq!(
            driver(&app, cpu),
            None,
            "an autonomous body was given a participant's authority — `acting_slot` \
             turns that into the primary seat, so a CPU actor would spend a human's \
             buffered press"
        );
    }

    /// THE POINT OF THE TYPE: possession REDIRECTS authority without moving a
    /// policy.
    ///
    /// the target keeps its own `Brain::StateMachine` throughout. There is no
    /// longer any other way for it to go — a `Brain` cannot name a driver — and
    /// this is what says the behaviour did not change when `restore_brain` died.
    #[test]
    fn a_live_possession_moves_the_primary_seats_authority_and_leaves_the_policy() {
        let mut app = App::new();
        app.init_resource::<PossessionState>();
        let home = app
            .world_mut()
            .spawn(DrivingParticipant(PlayerSlot::PRIMARY))
            .id();
        let target = app.world_mut().spawn(Brain::stand_still()).id();
        {
            let mut state = app.world_mut().resource_mut::<PossessionState>();
            state.get_mut(PlayerSlot::PRIMARY).home = Some(home);
            state.get_mut(PlayerSlot::PRIMARY).possessed = Some(target);
        }
        reconcile(&mut app);

        assert_eq!(
            driver(&app, target),
            Some(PlayerSlot::PRIMARY),
            "the possessed body is not being driven by the seat that possessed it"
        );
        assert_eq!(
            driver(&app, home),
            None,
            "the vacated home avatar still holds the primary seat's authority, so \
             two bodies answer one seat's press"
        );
        assert!(
            matches!(
                app.world().get::<Brain>(target),
                Some(Brain::StateMachine(_))
            ),
            "the reconcile reached into the target's POLICY — it may only decide \
             who drives, never what the body knows how to do on its own"
        );
    }

    /// A second seat is untouched by the primary's possession.
    ///
    /// the redirect takes the seat from the HOME avatar and from nowhere else;
    /// a version that cleared every `PRIMARY` holder — or every holder — would
    /// silently unseat a co-op partner the moment player one possessed something.
    #[test]
    fn possession_by_the_primary_seat_does_not_unseat_a_second_participant() {
        let mut app = App::new();
        app.init_resource::<PossessionState>();
        let one = app
            .world_mut()
            .spawn(DrivingParticipant(PlayerSlot::PRIMARY))
            .id();
        let two = app
            .world_mut()
            .spawn(DrivingParticipant(PlayerSlot(1)))
            .id();
        let target = app.world_mut().spawn(Brain::stand_still()).id();
        {
            let mut state = app.world_mut().resource_mut::<PossessionState>();
            state.get_mut(PlayerSlot::PRIMARY).home = Some(one);
            state.get_mut(PlayerSlot::PRIMARY).possessed = Some(target);
        }
        reconcile(&mut app);

        assert_eq!(driver(&app, target), Some(PlayerSlot::PRIMARY));
        assert_eq!(driver(&app, one), None);
        assert_eq!(
            driver(&app, two),
            Some(PlayerSlot(1)),
            "player two lost their body because player one possessed something"
        );
    }

    /// Authority is RETRACTED, not left behind.
    ///
    /// the release direction, which every latch on this road has got wrong at
    /// least once: a reconcile that only ever inserts leaves the possessed body
    /// driving forever, and the home avatar never gets its seat back.
    #[test]
    fn releasing_the_possession_returns_the_seat_to_the_body_that_owns_it() {
        let mut app = App::new();
        app.init_resource::<PossessionState>();
        let home = app
            .world_mut()
            .spawn(DrivingParticipant(PlayerSlot::PRIMARY))
            .id();
        let target = app.world_mut().spawn(Brain::stand_still()).id();
        {
            let mut state = app.world_mut().resource_mut::<PossessionState>();
            state.get_mut(PlayerSlot::PRIMARY).home = Some(home);
            state.get_mut(PlayerSlot::PRIMARY).possessed = Some(target);
        }
        app.add_systems(Update, project_driving_participant);
        app.update();
        assert_eq!(driver(&app, target), Some(PlayerSlot::PRIMARY));

        app.world_mut()
            .resource_mut::<PossessionState>()
            .get_mut(PlayerSlot::PRIMARY)
            .possessed = None;
        app.update();

        assert_eq!(
            driver(&app, target),
            None,
            "the released body is still holding the seat"
        );
        assert_eq!(
            driver(&app, home),
            Some(PlayerSlot::PRIMARY),
            "the home avatar never got its seat back"
        );
        assert_eq!(
            app.world()
                .resource::<PossessionState>()
                .get(PlayerSlot::PRIMARY)
                .home,
            None,
            "the `home` record outlived the possession it described — the next \
             body to hold the primary seat would be unseated by it"
        );
    }

    /// A driven body that VANISHED still hands the seat back.
    ///
    /// the failure this pins is being stranded driving nothing: the target is
    /// despawned mid-possession, and if the reconcile only reacted to
    /// `possessed == None` the human would hold a seat on a dead entity forever.
    #[test]
    fn a_despawned_target_hands_the_seat_back_to_the_home_avatar() {
        let mut app = App::new();
        app.init_resource::<PossessionState>();
        let home = app
            .world_mut()
            .spawn(DrivingParticipant(PlayerSlot::PRIMARY))
            .id();
        let target = app.world_mut().spawn(Brain::stand_still()).id();
        {
            let mut state = app.world_mut().resource_mut::<PossessionState>();
            state.get_mut(PlayerSlot::PRIMARY).home = Some(home);
            state.get_mut(PlayerSlot::PRIMARY).possessed = Some(target);
        }
        app.add_systems(Update, project_driving_participant);
        app.update();
        assert_eq!(driver(&app, target), Some(PlayerSlot::PRIMARY));

        app.world_mut().despawn(target);
        app.update();

        assert_eq!(
            driver(&app, home),
            Some(PlayerSlot::PRIMARY),
            "the driven body is gone and the seat did not come home"
        );
    }
}
