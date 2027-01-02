//! Capture a death before the simulation removes its bodies.
use super::*;
use ae::replay_messages::ReplayMessageReader;
use ambition_combat::death_rules::{ActorDiedMessage, OutOfPlay};
use ambition_platformer2d_shared_tangle::{
    lifecycle::{DefeatCommitted, LiveObjects},
    markers::PlayerEntity,
    schedule::{Platformer2dSimulationPhase, SimScheduleExt},
};
use ambition_world_port::behavior::*;

#[derive(Component, Clone, Debug, Default)]
pub(super) struct Defeats(Vec<BodyDefeated>, bool);

impl ae::snapshot::SnapshotState for Defeats {
    fn encode(&self, out: &mut Vec<u8>) {
        ae::snapshot::put_bool(out, self.1);
        let mut bytes = Vec::new();
        ambition_extension_sdk::structure::put(&self.0, &mut bytes);
        ae::snapshot::put_bytes(out, &bytes);
    }
    fn decode(r: &mut ae::snapshot::Reader<'_>) -> Option<Self> {
        let down = r.bool()?;
        let bytes = r.bytes()?;
        ambition_extension_sdk::wire::decode_all(bytes, ambition_extension_sdk::structure::read)
            .ok()
            .map(|facts| Self(facts, down))
    }
}

pub(super) fn install(app: &mut App) {
    let schedule = app.sim_schedule();
    app.add_systems(
        schedule,
        collect
            .in_set(Platformer2dSimulationPhase::GameplayEffects)
            .after(ambition_platformer2d_actor::body::apply_feature_hit_events)
            .after(ambition_platformer2d_session::death::open_death_interlude)
            .run_if(|admitted: Res<AdmittedExtensions>| {
                [
                    &BodyDefeatedPort::KEY,
                    &AllPlayersDownPort::KEY,
                    &PlayerReturnedPort::KEY,
                ]
                .into_iter()
                .any(|p| !admitted.0.bound_on(p).is_empty())
            })
            .run_if(
                ae::a_message_waits::<ActorDiedMessage>.or_else(ae::a_message_waits::<DefeatCommitted>),
            ),
    );
    app.add_observer(restart);
    app.install_extension_trigger::<PlayerReturnedPort, _>(
        ACTOR_THINK,
        "ambition_platformer2d_runtime",
        returns.run_if(any_with_component::<Returned>),
    );
    app.offer_extension_trigger::<AllPlayersDownPort>(ACTOR_THINK, "ambition_platformer2d_runtime");
    app.install_extension_trigger::<BodyDefeatedPort, _>(
        ACTOR_THINK,
        "ambition_platformer2d_runtime",
        deliver.run_if(any_with_component::<Defeats>),
    );
}

fn collect(
    mut commands: Commands,
    mut actors: ReplayMessageReader<DefeatCommitted>,
    mut participants: ReplayMessageReader<ActorDiedMessage>,
    mut roots: Query<(Entity, &LiveRoomInstance, Option<&mut Defeats>), With<RoomInstanceRoot>>,
    players: Query<&DrivingParticipant, With<PlayerEntity>>,
    active: Query<(Entity, Option<&BodyHealth>), (With<DrivingParticipant>, Without<OutOfPlay>)>,
    rooms: LiveRooms,
    specs: LiveRoomSpecs,
    objects: LiveObjects,
) {
    let mut facts = std::collections::BTreeMap::<LiveRoomInstance, Vec<BodyDefeated>>::new();
    for fact in actors.read() {
        facts.entry(fact.room).or_default().push(BodyDefeated {
            room: String::new(),
            object: fact.object,
            by: fact.by,
            is_player: fact.seat.is_some(),
            seat: fact.seat.map(u32::from),
            how: fact.how.to_owned(),
        });
    }
    for fact in participants.read() {
        let Some(room) = rooms.of(fact.victim) else {
            continue;
        };
        let seat = players.get(fact.victim).ok().map(|p| u32::from(p.0 .0));
        facts.entry(room).or_default().push(BodyDefeated {
            room: String::new(),
            object: objects.reference(fact.victim),
            by: fact.cause.attacker.and_then(|a| objects.reference(a)),
            is_player: true,
            seat,
            how: fact.cause.source.tag().to_owned(),
        });
    }
    for (root, room, mut pending) in &mut roots {
        let Some(mut rows) = facts.remove(room) else {
            continue;
        };
        let Some(spec) = specs.spec_of(root) else {
            continue;
        };
        let down = rows.iter().any(|row| row.is_player)
            && !active.iter().any(|(body, health)| {
                rooms.of(body) == Some(*room) && health.is_none_or(|h| h.alive())
            });
        rows.sort_by_key(|f| (f.seat, f.object));
        if rows.len() > 16 {
            warn!(
                "body_defeated in {}: drop {} events above the limit of 16",
                spec.id,
                rows.len() - 16
            );
            rows.truncate(16);
        }
        for row in &mut rows {
            row.room.clone_from(&spec.id);
        }
        if let Some(pending) = pending.as_deref_mut() {
            pending.0.extend(rows);
            pending.1 |= down;
        } else {
            commands.entity(root).insert(Defeats(rows, down));
        }
    }
}

fn deliver(
    mut commands: Commands,
    pending: Query<(Entity, &LiveRoomInstance, &Defeats)>,
    freeze: RoomFreeze,
    mut invocations: ResMut<ExtensionInvocations>,
) {
    let mut roots: Vec<_> = pending.iter().collect();
    roots.sort_by_key(|(_, room, _)| **room);
    for (root, _, pending) in roots {
        if freeze.scale_of(root) <= 0.0 {
            continue;
        }
        for (index, fact) in pending.0.iter().enumerate() {
            invocations.trigger::<BodyDefeatedPort>(
                &ACTOR_THINK,
                "body_defeated",
                root,
                Some(index as u32),
                false,
                fact.clone(),
            );
        }
        if pending.1 {
            invocations.trigger::<AllPlayersDownPort>(
                &ACTOR_THINK,
                "all_players_down",
                root,
                None,
                false,
                AllPlayersDown {
                    room: pending.0[0].room.clone(),
                },
            );
        }
        commands.entity(root).remove::<Defeats>();
    }
}

#[derive(Component, Clone, Copy, Debug)]
pub(super) struct Returned;
ae::snapshot_marker!(Returned);

fn restart(
    event: On<ae::BodyRestarted>,
    mut commands: Commands,
    down: Query<(), (With<PlayerEntity>, With<OutOfPlay>)>,
    admitted: Option<Res<AdmittedExtensions>>,
) {
    if down.contains(event.entity)
        && ambition_extension_host::trigger_is_bound::<PlayerReturnedPort>(admitted)
    {
        commands.entity(event.entity).insert(Returned);
    }
}

fn returns(
    mut commands: Commands,
    players: Query<(Entity, &DrivingParticipant), With<Returned>>,
    roots: Query<(Entity, &LiveRoomInstance), With<RoomInstanceRoot>>,
    freeze: RoomFreeze,
    specs: LiveRoomSpecs,
    mut invocations: ResMut<ExtensionInvocations>,
) {
    let mut players: Vec<_> = players.iter().collect();
    players.sort_by_key(|(_, driver)| driver.0 .0);
    for (body, driver) in players {
        if freeze.scale_of(body) <= 0.0 {
            continue;
        }
        let Some(room) = freeze.of(body) else {
            continue;
        };
        let Some((root, _)) = roots.iter().find(|(_, r)| **r == room) else {
            continue;
        };
        let Some(spec) = specs.spec_of(root) else {
            continue;
        };
        let seat = u32::from(driver.0 .0);
        invocations.trigger::<PlayerReturnedPort>(
            &ACTOR_THINK,
            "player_returned",
            root,
            Some(seat),
            false,
            PlayerReturned {
                room: spec.id.clone(),
                seat,
            },
        );
        commands.entity(body).remove::<Returned>();
    }
}
