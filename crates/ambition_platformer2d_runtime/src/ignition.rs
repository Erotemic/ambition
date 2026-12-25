//! Lower body-owned feedback at its existing extension phase.

use std::sync::Arc;

use ambition_extension_host::{
    Admitted, AdmittedExtensions, ExtensionAppExt, ExtensionOutbox, ExtensionSet, InBossConduct,
    InTechniqueExecution, LowersIn,
};
use ambition_extension_sdk::phases::{BOSS_CONDUCT, TECHNIQUE_EXECUTION};
use ambition_platformer2d_shared_tangle::{
    lifecycle::{
        register_room_write_retractor, LiveRoomInstance, RoomFreeze, RoomInstanceRoot, RoomReplay,
        SessionScopeActivated, SessionScopeSet,
    },
    schedule::SimScheduleExt,
    sim_id::SimId,
};
use ambition_platformer2d_world::governing_rules::RulesOf;
use ambition_vfx::{
    ignition::{
        valid_intensity, valid_key, IgnitionIntent, IgnitionLook, IgnitionLooks, IgnitionSource,
        DEFAULT_LOOK,
    },
    ignition_leases::IgnitionLeases,
};
use ambition_world_port::ignition::IgnitionPort;
use bevy::prelude::*;

pub(super) fn install(app: &mut App) {
    let sim = app.sim_schedule();
    app.init_resource::<IgnitionLeases>();
    app.add_message::<SessionScopeActivated>();
    app.add_systems(
        Update,
        clear_on_restore
            .in_set(SessionScopeSet::Activate)
            .run_if(on_message::<SessionScopeActivated>),
    );
    app.add_systems(
        sim,
        reconcile
            .after(ExtensionSet::Admit)
            .before(ExtensionSet::Phase(BOSS_CONDUCT))
            .before(ExtensionSet::Phase(TECHNIQUE_EXECUTION)),
    );
    register_room_write_retractor(app, "presentation.ignition", clear_room);
    app.install_extension_submitted_request::<IgnitionPort, _>(
        BOSS_CONDUCT,
        "ambition_platformer2d_runtime",
        lower::<InBossConduct>,
    );
    app.install_extension_submitted_request::<IgnitionPort, _>(
        TECHNIQUE_EXECUTION,
        "ambition_platformer2d_runtime",
        lower::<InTechniqueExecution>,
    );
}

pub fn clear_on_restore(leases: Option<ResMut<IgnitionLeases>>) {
    if let Some(mut leases) = leases {
        leases.clear();
    }
}

fn clear_room(world: &mut World, room: LiveRoomInstance, _saved_at: u64) {
    if let Some(mut leases) = world.get_resource_mut::<IgnitionLeases>() {
        leases.clear_room(room);
    }
}

fn reconcile(
    mut leases: ResMut<IgnitionLeases>,
    admitted: Option<Res<AdmittedExtensions>>,
    mut generation: Local<Option<Arc<Admitted>>>,
    replay: Option<Res<RoomReplay>>,
    time: Option<Res<ambition_time::WorldTime>>,
    pace: RoomFreeze,
    alive: Query<(), With<SimId>>,
    live: Query<&LiveRoomInstance, With<RoomInstanceRoot>>,
) {
    if let Some(admitted) = admitted.filter(|admitted| {
        generation
            .as_ref()
            .is_none_or(|old| !Arc::ptr_eq(old, &admitted.0))
    }) {
        *generation = Some(admitted.0.clone());
        leases.clear();
    }
    if replay.is_none() {
        leases.retain_rooms(|room| live.iter().any(|at| *at == room));
    }
    if leases.is_empty() {
        return;
    }
    let advances = time.is_none_or(|time| time.sim_dt() > 0.0);
    let room_scale = pace.for_bodies();
    leases.reconcile(|body, old_room| {
        if replay
            .as_ref()
            .is_some_and(|replay| !replay.allows(old_room))
        {
            return Some((old_room, false));
        }
        alive
            .contains(body)
            .then(|| (pace.of(body), advances && room_scale(body) > 0.0))
    });
}

fn lower<P: LowersIn>(
    mut outbox: ResMut<ExtensionOutbox>,
    mut leases: ResMut<IgnitionLeases>,
    profiles: RulesOf<IgnitionLooks>,
    ids: Query<&SimId>,
) {
    for submitted in outbox.drain::<IgnitionPort>(&P::PHASE) {
        let request = submitted.value;
        let body = submitted.scope;
        let Ok(id) = ids.get(body) else { continue };
        if !valid_key(&request.key) || !valid_intensity(request.intensity) {
            warn!(
                "{}: ignition on {id:?} has an invalid key or intensity",
                submitted.entry
            );
            continue;
        }
        let source = IgnitionSource {
            producer: submitted.entry.to_string(),
            key: request.key,
        };
        let room = profiles.room_of(body);
        let selected = profiles.in_live_room(room);
        if request.intensity == 0.0 {
            leases.renew(
                body,
                room,
                source,
                String::new(),
                IgnitionIntent {
                    look: IgnitionLook::FIRE,
                    intensity: 0.0,
                },
            );
            continue;
        }
        let name = request
            .look
            .as_deref()
            .or_else(|| leases.requested_look(body, &source))
            .or_else(|| selected.and_then(|looks| looks.default.as_deref()))
            .unwrap_or(DEFAULT_LOOK);
        let look = selected.map_or_else(
            || IgnitionLooks::default().resolve(Some(name)),
            |looks| looks.resolve(Some(name)),
        );
        let Some(look) = look else {
            warn!(
                "{}: ignition on {id:?} refers to unknown look '{name}'",
                submitted.entry
            );
            continue;
        };
        let name = name.to_owned();
        if !leases.renew(
            body,
            room,
            source,
            name,
            IgnitionIntent {
                look,
                intensity: request.intensity,
            },
        ) {
            warn!(
                "{}: ignition on {id:?} exceeded the limit on active sources",
                submitted.entry
            );
        }
    }
}
