//! A session clock stops during room replay. A room clock follows that room's pace.
use super::*;
use ambition_extension_host::{reload, Admitted};
use ambition_platformer2d_shared_tangle::lifecycle::{RoomReplay, SessionRoot};
use ambition_world_port::behavior::*;
use std::collections::BTreeMap;

struct Period {
    selector: String,
    seconds: f32,
    local: bool,
}

#[derive(Resource, Default)]
struct Periods(Vec<Period>);

fn periods(admitted: &Admitted) -> Result<Periods, String> {
    let mut out = Periods::default();
    for name in admitted.bound_on(&EveryPort::KEY).iter() {
        let local = name.strip_suffix(" in a room");
        let seconds = local
            .unwrap_or(name)
            .parse::<f32>()
            .ok()
            .filter(|n| n.is_finite() && *n > 0.0)
            .ok_or_else(|| {
                format!("every {name}: expected positive seconds and optional ' in a room'")
            })?;
        out.0.push(Period {
            selector: name.to_owned(),
            seconds,
            local: local.is_some(),
        });
    }
    Ok(out)
}

#[derive(Component, Default, Clone, Debug, serde::Serialize)]
pub(super) struct EventClock {
    started: bool,
    elapsed: BTreeMap<String, f64>,
}

impl EventClock {
    pub(super) fn probe(&self) -> u64 {
        ae::snapshot::checksum_bytes(&ae::snapshot::canonical::encode(self).expect("event state"))
    }
}

pub(super) fn install(app: &mut App) {
    reload::link_candidates_with(app, |_, _, candidate| periods(candidate).map(drop));
    reload::on_publication(app, |world, admitted| {
        world.insert_resource(periods(admitted).expect("invalid event period"))
    });
    app.install_extension_trigger::<RoomEnteredPort, _>(
        ACTOR_THINK,
        "ambition_platformer2d_runtime",
        entries
            .run_if(ambition_extension_host::trigger_is_bound::<RoomEnteredPort>)
            .run_if(not(resource_exists::<RoomReplay>)),
    );
    app.offer_extension_trigger::<GameBeganPort>(ACTOR_THINK, "ambition_platformer2d_runtime");
    app.offer_extension_trigger::<GameLoadedPort>(ACTOR_THINK, "ambition_platformer2d_runtime");
    app.install_extension_trigger::<EveryPort, _>(
        ACTOR_THINK,
        "ambition_platformer2d_runtime",
        clock.run_if(|admitted: Res<AdmittedExtensions>| {
            [&EveryPort::KEY, &GameBeganPort::KEY, &GameLoadedPort::KEY]
                .into_iter()
                .any(|key| !admitted.0.bound_on(key).is_empty())
        }),
    );
}

fn clock(
    mut commands: Commands,
    periods: Res<Periods>,
    mut roots: Query<
        (
            Entity,
            Option<&LiveRoomInstance>,
            Option<&mut EventClock>,
        ),
        Or<(With<SessionRoot>, With<RoomInstanceRoot>)>,
    >,
    time: Res<ambition_time::WorldTime>,
    save: Option<Res<ambition_persistence::save::AmbitionGameSave>>,
    freeze: RoomFreeze,
    replay: Option<Res<RoomReplay>>,
    specs: LiveRoomSpecs,
    mut invocations: ResMut<ExtensionInvocations>,
) {
    let mut roots: Vec<_> = roots.iter_mut().collect();
    roots.sort_by_key(|(_, room, ..)| room.copied());
    for (root, room, clock) in roots {
        if replay.as_ref().is_some_and(|r| !r.allows(room.copied())) {
            continue;
        }
        let local = room.is_some();
        if local && !periods.0.iter().any(|p| p.local) {
            continue;
        }
        let dt = time.sim_dt() * freeze.scale_of(root);
        if dt <= 0.0 {
            continue;
        }
        let mut new = EventClock::default();
        let mut clock = clock;
        let state = clock.as_deref_mut().unwrap_or(&mut new);
        if !local && !state.started {
            state.started = true;
            if save.as_deref().is_some_and(|save| save.was_opened()) {
                invocations.trigger::<GameLoadedPort>(
                    &ACTOR_THINK,
                    "game_loaded",
                    root,
                    None,
                    false,
                    GameLoaded {},
                );
            } else {
                invocations.trigger::<GameBeganPort>(
                    &ACTOR_THINK,
                    "game_began",
                    root,
                    None,
                    false,
                    GameBegan {},
                );
            }
        }
        for period in periods.0.iter().filter(|p| p.local == local) {
            let elapsed = if let Some(e) = state.elapsed.get_mut(&period.selector) {
                e
            } else {
                state.elapsed.entry(period.selector.clone()).or_default()
            };
            *elapsed += dt as f64;
            if *elapsed < period.seconds as f64 {
                continue;
            }
            *elapsed %= period.seconds as f64;
            invocations.trigger::<EveryPort>(
                &ACTOR_THINK,
                period.selector.clone(),
                root,
                None,
                false,
                Every {
                    seconds: period.seconds,
                    room: room.and_then(|_| specs.spec_of(root)).map(|r| r.id.clone()),
                },
            );
        }
        if clock.is_none() {
            commands.entity(root).insert(new);
        }
    }
}

/// The room can stay live when a second participant enters it.
fn entries(
    mut commands: Commands,
    mut home: Query<(Entity, Option<&mut Visits>), With<SessionRoot>>,
    players: Query<(Entity, &DrivingParticipant)>,
    rooms: LiveRooms,
    specs: LiveRoomSpecs,
    mut invocations: ResMut<ExtensionInvocations>,
) {
    let Ok((root, mut visits)) = home.single_mut() else {
        return;
    };
    let mut new = Visits::default();
    let state = visits.as_deref_mut().unwrap_or(&mut new);
    let mut present = Vec::new();
    let mut arrivals = Vec::new();
    for (player, driver) in &players {
        let seat = driver.0 .0;
        present.push(seat);
        let Some(room) = rooms.of(player) else {
            continue;
        };
        if state
            .current
            .get(&seat)
            .is_some_and(|(id, _)| *id == room.ordinal())
        {
            continue;
        }
        let Some(spec) = specs.spec_of(player) else {
            continue;
        };
        let from = state
            .current
            .insert(seat, (room.ordinal(), spec.id.clone()))
            .map(|(_, id)| id);
        let is_first = state.seen.insert((seat, spec.id.clone()));
        arrivals.push(RoomEntered {
            room: spec.id.clone(),
            seat: seat.into(),
            from,
            is_first,
        });
    }
    state.current.retain(|seat, _| present.contains(seat));
    arrivals.sort_by_key(|arrival| arrival.seat);
    for arrival in arrivals.drain(..) {
        invocations.trigger::<RoomEnteredPort>(
            &ACTOR_THINK,
            "room_entered",
            root,
            Some(arrival.seat),
            false,
            arrival,
        );
    }
    if visits.is_none() {
        commands.entity(root).insert(new);
    }
}

#[derive(Component, Default, Clone, Debug, serde::Serialize)]
pub(super) struct Visits {
    current: BTreeMap<u8, (u32, String)>,
    seen: std::collections::BTreeSet<(u8, String)>,
}
impl Visits {
    pub(super) fn probe(&self) -> u64 {
        ae::snapshot::checksum_bytes(&ae::snapshot::canonical::encode(self).expect("event state"))
    }
}
