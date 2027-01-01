//! Assign a guard only after the news arrives. Keep the participant's identity
//! through the walk and the conversation.
use super::commands::{close, direct};
use super::*;
use ambition_authored_logic::AuthoredArg::{Name, Number, Occupant};
use ambition_combat::{OutOfPlay, components::HealthFloor};
use ambition_platformer2d_actor::body::{address, direction::DirectedFrom, journey::Journey};
use ambition_platformer2d_session::rooms::passage::ZonePassage;
use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, SceneHold};

fn talking(world: &World, e: Entity) -> bool {
    #[cfg(feature = "dialogue")]
    return world
        .get_resource::<ambition_conversation::ActiveConversation>()
        .is_some_and(|talk| talk.of_body(e).is_some());
    #[cfg(not(feature = "dialogue"))]
    {
        let _ = (world, e);
        false
    }
}

fn guards(world: &mut World, law: &Law, room: LiveRoomInstance) -> BTreeMap<SimId, Entity> {
    world.query_filtered::<(Entity,&SimId,&InRoomInstance,&CharacterForm,&BodyHealth),Without<DrivingParticipant>>()
        .iter(world).filter(|(_,_,at,form,h)|at.0==room && h.alive() && law.guards.contains(form.id()))
        .map(|(body,id,..)|(id.clone(),body)).collect()
}

#[derive(Component)]
pub(crate) struct SparedByLaw;

/// Restore the floor from the current case after rollback or a change of body.
pub(crate) fn protect(
    mut commands: Commands,
    ledger: Res<LawLedger>,
    bodies: Query<
        (
            Entity,
            &SimId,
            Has<DrivingParticipant>,
            Has<SparedByLaw>,
            Option<&HealthFloor>,
        ),
        Or<(With<DrivingParticipant>, With<SparedByLaw>)>,
    >,
) {
    for (body, who, driven, marked, floor) in &bodies {
        let spared = driven
            && ledger.pursuits.iter().any(|((_, offender), case)| {
                offender == who && matches!(case.phase, Phase::Resisting | Phase::GuardStruck)
            });
        if spared && floor.is_none_or(|floor| floor.0 < 1) {
            commands
                .entity(body)
                .try_insert((SparedByLaw, HealthFloor(1)));
        } else if !spared && marked {
            commands
                .entity(body)
                .try_remove::<(SparedByLaw, HealthFloor)>();
        }
    }
}

pub(super) fn resist(
    world: &mut World,
    law: &Law,
    room: LiveRoomInstance,
    body: Entity,
    who: &SimId,
) {
    world.entity_mut(body).insert((SparedByLaw, HealthFloor(1)));
    for (id, e) in guards(world, law, room) {
        if world.get::<Journey>(e).is_some()
            || talking(world, e)
            || world.get::<Fighting>(e).is_some_and(|f| f.foe != *who)
        {
            continue;
        }
        direct(
            world,
            room,
            "fight_to_yield",
            vec![Occupant(id, room), Occupant(who.clone(), room)],
        );
    }
}

pub(super) fn speak(
    In((body, room, key)): In<(Entity, LiveRoomInstance, &'static str)>,
    people: Query<(&CharacterForm, &BodyKinematics)>,
    catalog: Res<CharacterCatalog>,
    tick: Res<SimTick>,
    mut vfx: MessageWriter<ambition_vfx::vfx::VfxInRoom>,
) {
    if let Ok((form, pose)) = people.get(body) {
        say(body, form, pose, room, key, tick.0, &catalog, &mut vfx);
    }
}

fn visible(world: &mut World, room: LiveRoomInstance, e: Entity, at: Vec2) -> bool {
    let mut roots = world.query::<(&LiveRoomInstance, &RoomGeometry)>();
    let solids = roots
        .iter(world)
        .find(|(r, _)| **r == room)
        .map(|(_, g)| &g.0);
    world.get::<BodyKinematics>(e).is_some_and(|pose| {
        sees(
            solids,
            eye_of(pose.pos, pose.canonical_size),
            pose.facing.signum(),
            at,
        )
    })
}

fn finish(world: &mut World, p: &mut Pursuit, tick: u64, rest: u64) {
    if let Some((id, room)) = p.guard.take().zip(p.room.take()) {
        direct(world, room, "release", vec![Occupant(id.clone(), room)]);
        world
            .resource_mut::<LawLedger>()
            .rest
            .insert((room, id), tick + rest);
    }
    p.phase = Phase::Wanted;
    p.since = tick;
}

fn step(
    world: &mut World,
    case: &Case,
    law: &Law,
    p: &mut Pursuit,
    body: Entity,
    at: RoomWrite,
    minute: i64,
) {
    let (name, who) = case;
    let RoomWrite { room, tick } = at;
    let Some(level) =
        ambition_platformer2d_world::rooms::live_room_definition_in(world, Some(room))
    else {
        return;
    };
    let here = &level.spec().id;
    let local = law.rooms.contains(here);
    let amount = world.resource::<LawLedger>().owed(name, who);
    let elapsed = tick.saturating_sub(p.since);
    match p.phase {
        Phase::Arrest => {
            let Some(cell) = &law.cell else {
                finish(world, p, tick, 600);
                return;
            };
            if here == &cell.room {
                p.phase = Phase::InCell;
                if let Some((clerk, mark)) = &cell.desk {
                    direct(
                        world,
                        room,
                        "walk_to",
                        vec![
                            Name(clerk.clone()),
                            Name(mark.clone()),
                            Name("keeps_to_its_tasks".into()),
                        ],
                    );
                }
                p.since = tick;
            } else if elapsed >= 60 {
                super::commands::arrest(world, case, body, at, &cell.room);
                p.since = tick;
            }
            return;
        }
        Phase::InCell => {
            if law.cell.as_ref().is_none_or(|cell| here != &cell.room) {
                world.resource_mut::<LawLedger>().charge(
                    at,
                    case.clone(),
                    "escape".into(),
                    law.escape,
                    true,
                    minute,
                );
                let witnesses: BTreeMap<_,_> = world.query_filtered::<(&SimId,Entity,&InRoomInstance),Without<DrivingParticipant>>()
                    .iter(world).filter(|(_,_,r)|r.0==room)
                    .map(|(id,e,_)|(id.clone(),e)).collect();
                for witness in witnesses.into_values() {
                    let _ = world.run_system_cached_with(speak, (witness, room, "law.escape"));
                }
                p.phase = Phase::Wanted;
                p.since = tick;
            }
            return;
        }
        Phase::GuardStruck => {
            if p.room == Some(room) {
                resist(world, law, room, body, who);
                p.phase = Phase::Resisting;
                p.since = tick;
            } else {
                finish(world, p, tick, 3600);
            }
            return;
        }
        Phase::Resisting => {
            let fight_room = p.room.unwrap_or(room);
            let fighters = guards(world, law, fight_room);
            let down = world
                .get::<BodyHealth>(body)
                .is_some_and(|h| h.current() == 1);
            if !down
                && room == fight_room
                && (elapsed < 12
                    || fighters
                        .values()
                        .any(|e| world.get::<Fighting>(*e).is_some_and(|f| f.foe == *who)))
            {
                return;
            }
            world
                .entity_mut(body)
                .remove::<(SparedByLaw, HealthFloor)>();
            for (id, e) in fighters {
                if world
                    .get::<Fighting>(e)
                    .is_some_and(|fight| fight.foe != *who)
                {
                    continue;
                }
                if world.get::<BodyHealth>(e).is_some_and(|h| h.current() == 1) {
                    let _ = world.run_system_cached_with(speak, (e, fight_room, "law.yield"));
                }
                direct(
                    world,
                    fight_room,
                    "stand_down",
                    vec![Occupant(id.clone(), fight_room)],
                );
                world
                    .resource_mut::<LawLedger>()
                    .rest
                    .insert((fight_room, id), tick + 3600);
            }
            finish(world, p, tick, 3600);
            if down {
                if let Some(mut health) = world.get_mut::<BodyHealth>(body) {
                    let add = (health.max() / 2 - health.current()).max(0);
                    health.heal(add);
                }
                if let Some(cell) = &law.cell {
                    p.phase = Phase::Arrest;
                    super::commands::arrest(world, case, body, at, &cell.room);
                }
            }
            return;
        }
        Phase::Challenge => {
            if !talking(world, body) {
                finish(world, p, tick, 1200);
            }
            return;
        }
        Phase::Approach if p.room != Some(room) || elapsed >= 720 => {
            finish(world, p, tick, 600);
            return;
        }
        Phase::Told if elapsed < 60 * u64::from(law.word_seconds) => return,
        Phase::Told => {
            p.phase = Phase::Wanted;
            p.since = tick;
        }
        _ => {}
    }
    if !local
        || !world.get::<BodyHealth>(body).is_some_and(|h| h.alive())
        || world.get::<OutOfPlay>(body).is_some()
        || world.get::<ZonePassage>(body).is_some()
        || talking(world, body)
        || world
            .query::<(&LiveRoomInstance, &SceneHold)>()
            .iter(world)
            .any(|(r, hold)| *r == room && hold.0)
    {
        return;
    }
    let Some(pos) = world.get::<BodyKinematics>(body).map(|k| k.pos) else {
        return;
    };
    let available = guards(world, law, room);
    if let Some(id) = &p.guard {
        let Some(&guard) = available.get(id) else {
            finish(world, p, tick, 600);
            return;
        };
        if visible(world, room, guard, pos)
            && world
                .get::<BodyKinematics>(guard)
                .is_some_and(|k| k.pos.distance(pos) <= 128.)
            && address(world, guard, body, &law.talk).is_ok()
        {
            p.phase = Phase::Challenge;
            p.since = tick;
        }
        return;
    }
    if amount < law.arrest_at && p.warned {
        return;
    }
    for (id, guard) in available {
        let ledger = world.resource::<LawLedger>();
        if ledger.rest.contains_key(&(room, id.clone()))
            || ledger
                .pursuits
                .values()
                .any(|other| other.room == Some(room) && other.guard.as_ref() == Some(&id))
            || world.get::<Journey>(guard).is_some()
            || world.get::<DirectedFrom>(guard).is_some()
            || world.get::<Fighting>(guard).is_some()
            || talking(world, guard)
            || !visible(world, room, guard, pos)
        {
            continue;
        }
        if amount < law.arrest_at {
            let _ = world.run_system_cached_with(speak, (guard, room, "law.warning"));
            p.warned = true;
        } else {
            let _ = world.run_system_cached_with(speak, (guard, room, "law.halt"));
            p.guard = Some(id.clone());
            p.room = Some(room);
            p.phase = Phase::Approach;
            p.since = tick;
            direct(
                world,
                room,
                "approach",
                vec![
                    Occupant(id, room),
                    Occupant(who.clone(), room),
                    Number(72.),
                    Name("keeps_to_its_tasks".into()),
                ],
            );
        }
        break;
    }
}

pub(crate) fn due(tick: Res<SimTick>, ledger: Res<LawLedger>) -> bool {
    tick.0 % 6 == 0
        && (!ledger.pursuits.is_empty()
            || !ledger.rows.recent.is_empty()
            || !ledger.sentences.is_empty()
            || !ledger.rest.is_empty())
}

pub(crate) fn advance(world: &mut World) {
    let tick = world.resource::<SimTick>().0;
    let minute = crate::law::report_minute(world.resource(), world.get_resource());
    let mut ledger = world.resource_mut::<LawLedger>();
    ledger.rows.settle(tick);
    ledger
        .sentences
        .retain(|_, write| tick.saturating_sub(write.tick) < 180);
    ledger.rest.retain(|_, until| *until > tick);
    let cases: Vec<_> = ledger.pursuits.keys().cloned().collect();
    for case in cases {
        let (name, who) = &case;
        let Some(law) = world.resource::<LawBook>().0.get(name).cloned() else {
            continue;
        };
        let Some(mut p) = world.resource::<LawLedger>().pursuits.get(&case).cloned() else {
            continue;
        };
        let suspended = law.excused(world.get_resource());
        let Some((body, room)) = world
            .query_filtered::<(Entity, &SimId, &InRoomInstance), With<DrivingParticipant>>()
            .iter(world)
            .find(|(_, id, _)| !suspended && *id == who)
            .map(|(e, _, room)| (e, room.0))
        else {
            if matches!(
                p.phase,
                Phase::Approach | Phase::Challenge | Phase::GuardStruck | Phase::Resisting
            ) {
                if p.phase == Phase::Resisting {
                    if let Some(body) = world
                        .query::<(Entity, &SimId)>()
                        .iter(world)
                        .find(|(_, id)| *id == who)
                        .map(|(body, _)| body)
                    {
                        world
                            .entity_mut(body)
                            .remove::<(SparedByLaw, HealthFloor)>();
                    }
                    if let Some(room) = p.room {
                        for (id, e) in guards(world, &law, room) {
                            if world.get::<Fighting>(e).is_some_and(|f| f.foe == *who) {
                                direct(world, room, "stand_down", vec![Occupant(id, room)]);
                            }
                        }
                    }
                }
                finish(world, &mut p, tick, 600);
                world.resource_mut::<LawLedger>().pursuits.insert(case, p);
            }
            continue;
        };
        let at = RoomWrite { room, tick };
        let ledger = world.resource::<LawLedger>();
        if matches!(p.phase, Phase::Told | Phase::Wanted)
            && law.forget_hours > 0
            && ledger
                .last
                .get(&(name.clone(), who.as_str().to_owned()))
                .is_some_and(|since| minute - *since >= 60 * i64::from(law.forget_hours))
        {
            close(world, &case, at, "forgotten");
            continue;
        }
        step(world, &case, &law, &mut p, body, at, minute);
        if let Some(current) = world.resource_mut::<LawLedger>().pursuits.get_mut(&case) {
            *current = p;
        }
    }
}
